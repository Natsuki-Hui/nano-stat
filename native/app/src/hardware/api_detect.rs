//! 前台进程图形接口与帧生成配置证据。
//!
//! API 优先使用目标进程的 ETW provider 活动；只有单一图形模块时才采用有限的
//! 模块证据。混合模块不能区分预加载、探测、包装层与渲染后端，保持未知或 DXGI。
//! 安装目录仅说明部署了什么，不参与 API 判定，也不证明 FG 已开启。
//!
//! FG 状态表示已识别配置中的明确开关，不表示运行时已生效或正在产出生成帧。
//! 模组配置可能需要重启，游戏也可能拒绝该配置；SDK、安装记录不代替开关。
//! 模块及配置探测按 PID 有限节流，成功、关闭和未知均定期刷新；ETW 每次读取。

use once_cell::sync::Lazy;
use std::collections::HashSet;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_NO_MORE_FILES, FILETIME, HANDLE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Module32FirstW, Module32NextW, MODULEENTRY32W, TH32CS_SNAPMODULE,
    TH32CS_SNAPMODULE32,
};
use windows_sys::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};

use super::fps;

const REFRESH_INTERVAL: Duration = Duration::from_secs(3);
const MAX_CONFIG_BYTES: u64 = 64 * 1024;
const MAX_STATUS_BYTES: u64 = 128 * 1024;
/// 仅在拿不到进程启动时间时用文件年龄兜底；模组只在状态变化时写文件，不能按年龄过期。
const RTX_STATUS_MAX_AGE: Duration = Duration::from_secs(120);
const RTX_STATUS_START_SLOP: Duration = Duration::from_secs(5);
const RTX_STATUS_RELATIVE: &str = "rtx-encore-logs/rtx-encore-status.json";
/// VODKA（内置 Universal MFG-Unlocker）在 exe 目录写出的实时状态快照。
const RTX_MFG_STATUS_FILE: &str = "RTXMFG-Universal.status.json";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct FgConfig {
    enabled: Option<bool>,
    selected_type: Option<&'static str>,
}

impl FgConfig {
    /// 只有配置明确开启时才返回已识别的技术选择。
    fn enabled_type(self) -> Option<&'static str> {
        if self.enabled == Some(true) {
            self.selected_type
        } else {
            None
        }
    }
}

#[derive(Clone, Debug, Default)]
struct InstallEvidence {
    // 仅用于诊断：即使只有一家 SDK，也不能据此推出开启或所选技术。
    deployment_candidates: Vec<&'static str>,
    config: FgConfig,
    config_source: Option<&'static str>,
    /// 已知模组状态文件明确报告的当前活动 FG（如 Longshot 的 RTX Encore 模组）。
    runtime_fg: Option<FgModule>,
}

#[derive(Clone, Debug, Default)]
struct Snapshot {
    module_api: Option<&'static str>,
    /// 能明确标识主渲染器的模块，比同进程内的辅助 API 运行时事件更可靠。
    renderer_api: Option<&'static str>,
    install: Option<InstallEvidence>,
    /// 进程内 FG 运行库证据，与配置层独立。
    fg_module: Option<FgModule>,
}

/// 帧生成模块证据：只证明对应 FG 运行库已加载，不证明本帧真的插了帧。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FgModule {
    Dlss,
    Fsr,
    Xess,
}

impl FgModule {
    fn label(self) -> &'static str {
        match self {
            FgModule::Dlss => "DLSS FG",
            FgModule::Fsr => "FSR FG",
            FgModule::Xess => "XeSS FG",
        }
    }
}

/// 帧生成结论来源，调用方据此决定证据强度。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FgEvidence {
    /// 第三方模组配置明确写出的开关：只说明配置，不代表运行时已插帧。
    Config,
    /// 已知模组状态文件明确报告当前活动的 FG（进程号匹配且状态新鲜）。
    Runtime,
    /// 进程内已加载对应 FG 运行库：运行时证据。
    Module,
}

#[derive(Default)]
struct ProbeCache {
    pid: Option<u32>,
    sampled_at: Option<Instant>,
    snapshot: Snapshot,
}

impl ProbeCache {
    /// PID 变化或节流到期时重新采集模块及配置。
    fn due(&self, pid: u32, now: Instant) -> bool {
        self.pid != Some(pid)
            || self.sampled_at.is_none_or(|last| {
                now.saturating_duration_since(last) >= REFRESH_INTERVAL
            })
    }

    /// 原子更新同一 PID 对应的缓存快照。
    fn store(&mut self, pid: u32, now: Instant, snapshot: Snapshot) {
        self.pid = Some(pid);
        self.sampled_at = Some(now);
        self.snapshot = snapshot;
    }
}

static CACHE: Lazy<Mutex<ProbeCache>> = Lazy::new(|| Mutex::new(ProbeCache::default()));

#[derive(Clone, Copy, Debug, Default)]
struct RuntimeHits {
    d3d12: bool,
    d3d11: bool,
    d3d9: bool,
    present: bool,
}

/// 获取当前目标的近期运行时活动线索，不将其当作主交换链证明。
fn runtime_hits() -> RuntimeHits {
    // 这些标记由 fps 随目标 PID 切换重置；调用方须先设置同一目标 PID。
    let (d3d12, d3d11, d3d9, present) = fps::provider_hits();
    RuntimeHits {
        d3d12,
        d3d11,
        d3d9,
        present,
    }
}

/// ETW 运行时活动优先，模块单一只作降级线索；不接收目录 SDK 作为 API 证据。
fn select_api(hits: RuntimeHits, module_api: Option<&'static str>) -> Option<&'static str> {
    if hits.d3d12 && (hits.d3d11 || hits.d3d9) {
        // 混合活动既可能是包装层，也可能是能力探测；没有主渲染链归因就不猜 DX12。
        hits.present.then_some("DXGI")
    } else if hits.d3d12 {
        Some("DX12")
    } else if hits.d3d11 && hits.d3d9 {
        // 两种运行时都有活动且无 D3D12 证据，缺少主渲染链路归属，不能猜。
        hits.present.then_some("DXGI")
    } else if hits.d3d11 {
        Some("DX11")
    } else if hits.d3d9 {
        Some("DX9")
    } else {
        module_api.or_else(|| hits.present.then_some("DXGI"))
    }
}

/// 少数包装器会明确提供主渲染器模块；这比同时加载的 DXGI/D3D 兼容层更有判别力。
/// Longshot 的 `longshot_vk.dll` 是其 Vulkan 渲染器（其运行日志也标记 renderer Vulkan）。
fn explicit_renderer_api(module: &str) -> Option<&'static str> {
    match module.to_ascii_lowercase().as_str() {
        "longshot_vk.dll" => Some("Vulkan"),
        _ => None,
    }
}

/// 明确的渲染器模块优先于同一进程中为互操作/辅助功能加载的 API 运行时。
fn select_api_with_renderer(
    hits: RuntimeHits,
    module_api: Option<&'static str>,
    renderer_api: Option<&'static str>,
) -> Option<&'static str> {
    renderer_api.or_else(|| select_api(hits, module_api))
}

/// 在配置结论之外附带证据来源与模块命中的技术，供调用方区分证据强度。
fn ensure_full(
    pid: Option<u32>,
) -> (
    Option<&'static str>,
    FgConfig,
    Option<(FgModule, FgEvidence)>,
    RuntimeHits,
) {
    let Some(pid) = pid.filter(|p| *p != 0 && *p != std::process::id()) else {
        *CACHE.lock().unwrap() = ProbeCache::default();
        return (None, FgConfig::default(), None, RuntimeHits::default());
    };
    let snapshot = {
        // 合并 PID、时间和结果为一把锁，避免并发调用把不同 PID 的缓存拼接。
        let mut cache = CACHE.lock().unwrap();
        let now = Instant::now();
        if cache.due(pid, now) {
            let (module_api, renderer_api, fg_module) = scan_modules(pid);
            let snapshot = Snapshot {
                module_api,
                renderer_api,
                install: scan_install_dir(pid),
                fg_module,
            };
            cache.store(pid, now, snapshot);
        }
        cache.snapshot.clone()
    };
    let install = snapshot.install.as_ref();
    let config = install.map(|e| e.config).unwrap_or_default();
    let runtime_fg = install.and_then(|e| e.runtime_fg);
    // 活动中的模组状态优先于游戏开关（模组可能接管原生 FG）；没有状态时再按配置/模块。
    let evidence = choose_fg_evidence(runtime_fg, config, snapshot.fg_module);
    let hits = runtime_hits();
    (
        select_api_with_renderer(hits, snapshot.module_api, snapshot.renderer_api),
        config,
        evidence,
        hits,
    )
}

/// 一次探针的合并结果：同一次快照同时给出渲染模式、配置开关与帧生成证据，
/// 避免每轮采样重复加锁/克隆，也避免几个字段来自相邻两次采样而不一致。
#[derive(Clone, Copy, Debug, Default)]
pub struct FgProbe {
    pub api: Option<&'static str>,
    pub enabled: Option<bool>,
    pub signal: Option<(&'static str, FgEvidence)>,
    /// 本轮 ETW 是否捕获到目标进程的实际渲染/Present 活动（而非仅加载了模块）。
    pub runtime_active: bool,
}

/// 是否属于可识别的图形渲染模式；用于窗口化前台程序按渲染证据识别并贴靠。
pub fn is_render_mode(api: Option<&str>) -> bool {
    matches!(
        api.map(str::trim),
        Some("DX9" | "DX11" | "DX12" | "Vulkan" | "DXGI" | "OpenGL")
    )
}

/// 采集目标进程的一轮完整 API / 帧生成线索。
pub fn probe(pid: Option<u32>) -> FgProbe {
    let (api, config, evidence, hits) = ensure_full(pid);
    let signal = evidence.and_then(|(module, source)| {
        // 显式配置为关时不下沉到模块证据：用户关的就是关的。
        // 但已知模组状态明确报告活动中的 FG 时，实际接管优先于游戏原生开关。
        if source != FgEvidence::Runtime
            && config.enabled == Some(false)
            && config.enabled_type().is_none()
        {
            return None;
        }
        Some((module.label(), source))
    });
    FgProbe {
        api,
        enabled: config.enabled,
        signal,
        runtime_active: hits.d3d12 || hits.d3d11 || hits.d3d9 || hits.present,
    }
}

/// 检测目标进程的 API 线索；ETW provider 活动也不保证它是唯一主渲染后端。
/// 无命中且模块混合或不可读时返回 None；仅 Present 命中时可退回 DXGI。
#[allow(dead_code)]
pub fn detect(pid: Option<u32>) -> Option<&'static str> {
    probe(pid).api
}

/// 已识别配置中的 FG 开关：明确开启/关闭为 true/false，缺失、无效为 None。
/// 这不是运行时生效检测；例如模组关闭不能证明游戏原生 FG 管线也已关闭。
#[allow(dead_code)]
pub fn fg_enabled(pid: Option<u32>) -> Option<bool> {
    probe(pid).enabled
}

/// 帧生成的证据结论；原生 FG（无模组配置文件）只能落到 Module 这一档。
/// 返回 None 表示既无可读配置、也不在进程模块里见到任何 FG 运行库。
pub fn fg_signal(pid: Option<u32>) -> Option<(&'static str, FgEvidence)> {
    probe(pid).signal
}

/// PresentMon 的逐帧标记优先；没有逐帧标签时，接受明确开启的已知配置
/// （如绝区零的 dlssg_sm86.ini）或进程号匹配且新鲜的活动模组状态，
/// 仍不凭已加载 DLL 猜测，避免把预加载模块误报成正在使用的 FG。
pub fn select_fg_type(
    displayed: Option<&str>,
    signal: Option<(&str, FgEvidence)>,
) -> Option<String> {
    if let Some(label) = displayed {
        return Some(label.to_string());
    }
    match signal {
        Some((label, FgEvidence::Config | FgEvidence::Runtime)) => Some(label.to_string()),
        _ => None,
    }
}

/// 依次选择运行时模组状态、明确开启配置、最后才是弱模块线索。
fn choose_fg_evidence(
    runtime_fg: Option<FgModule>,
    config: FgConfig,
    fg_module: Option<FgModule>,
) -> Option<(FgModule, FgEvidence)> {
    if let Some(module) = runtime_fg {
        return Some((module, FgEvidence::Runtime));
    }
    match (config.enabled_type(), fg_module) {
        (Some(name), _) => module_from_label(name).map(|module| (module, FgEvidence::Config)),
        (None, Some(module)) => Some((module, FgEvidence::Module)),
        (None, None) => None,
    }
}

/// 配置里写明的技术名映射回模块枚举，供证据来源统一。
fn module_from_label(label: &'static str) -> Option<FgModule> {
    match label {
        "DLSS FG" => Some(FgModule::Dlss),
        "FSR FG" => Some(FgModule::Fsr),
        "XeSS FG" => Some(FgModule::Xess),
        _ => None,
    }
}

/// 诊断通道分开报告模块线索、部署候选、配置开关和目标 ETW 活动，不混称实测渲染。
#[doc(hidden)]
#[allow(dead_code)]
pub fn diag_channels(pid: u32) -> String {
    let (modules, renderer_api, fg_module) = scan_modules(pid);
    let dir = scan_install_dir(pid);
    let hits = runtime_hits();
    let signal = fg_signal(Some(pid));
    format!(
        "modules={:?} renderer_api={:?} fg_module={:?} fg_signal={:?} install_dir={:?} fg_config_source={:?} fg_config={:?} fg_runtime={:?} d3d12_hit={} d3d11_hit={} d3d9_hit={} present_hit={} api={:?} fg_semantics=displayed_or_runtime_or_config_not_preloaded",
        modules, renderer_api, fg_module, signal, dir.as_ref().map(|e| &e.deployment_candidates),
        dir.as_ref().and_then(|e| e.config_source), dir.as_ref().map(|e| e.config),
        dir.as_ref().and_then(|e| e.runtime_fg),
        hits.d3d12, hits.d3d11, hits.d3d9, hits.present,
        select_api_with_renderer(hits, modules, renderer_api),
    )
}

/// 模块加载不是逐帧渲染证据；仅一种候选时给有限线索，多种候选不设优先级。
fn classify_modules(
    has_vulkan: bool,
    has_d3d12: bool,
    has_d3d11: bool,
    has_d3d9: bool,
    has_opengl: bool,
) -> Option<&'static str> {
    let candidates = [
        (has_vulkan, "Vulkan"),
        (has_d3d12, "DX12"),
        (has_d3d11, "DX11"),
        (has_d3d9, "DX9"),
        (has_opengl, "OpenGL"),
    ];
    let mut loaded = candidates.iter().filter(|(present, _)| *present);
    let api = loaded.next()?.1;
    if loaded.next().is_none() {
        Some(api)
    } else {
        None
    }
}

/// 枚举已加载模块；快照失败或枚举失败保持未知，磁盘 SDK / 代理文件存在不参与本通道。
/// 返回的渲染器标记仅认明确的已知后端模块；普通 Vulkan/D3D 模块组合仍保持未知。
fn scan_modules(pid: u32) -> (Option<&'static str>, Option<&'static str>, Option<FgModule>) {
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, pid);
        if snap.is_null() || snap == INVALID_HANDLE_VALUE {
            return (None, None, None);
        }
        let mut entry = MODULEENTRY32W {
            dwSize: std::mem::size_of::<MODULEENTRY32W>() as u32,
            ..std::mem::zeroed()
        };
        let mut has_vulkan = false;
        let mut has_d3d12 = false;
        let mut has_d3d11 = false;
        let mut has_d3d9 = false;
        let mut has_opengl = false;
        let mut renderer_api = None;
        // 一家命中即算该技术已加载；同时加载多家时不猜主用哪家。
        let mut fg_dlss = false;
        let mut fg_fsr = false;
        let mut fg_xess = false;
        if Module32FirstW(snap, &mut entry) != 0 {
            loop {
                match module_name(&entry).as_str() {
                    "vulkan-1.dll" => has_vulkan = true,
                    "d3d12.dll" => has_d3d12 = true,
                    // D3D10 保留现有 DX11 显示分组，但不将 d3d11on12.dll 包装层当 D3D11。
                    "d3d11.dll" | "d3d10.dll" | "d3d10_1.dll" => has_d3d11 = true,
                    "d3d9.dll" => has_d3d9 = true,
                    "opengl32.dll" => has_opengl = true,
                    // FG 运行库：加载即说明游戏启动了该技术的帧生成管线。
                    "nvngx_dlssg.dll" | "sl.dlss_g.dll" => fg_dlss = true,
                    "amd_fidelityfx_framegeneration_dx12.dll" => fg_fsr = true,
                    "libxess_fg.dll" => fg_xess = true,
                    // Longshot 日志确认该模块是主 Vulkan 渲染器；其 NGX/互操作可能
                    // 同时加载 D3D 运行库，不能据此覆盖 Vulkan 判定。
                    "longshot_vk.dll" => renderer_api = explicit_renderer_api("longshot_vk.dll"),
                    _ => {}
                }
                if Module32NextW(snap, &mut entry) == 0 {
                    // 中途枚举失败不是完整模块集合，不能将残缺的单一候选当依据。
                    if GetLastError() != ERROR_NO_MORE_FILES {
                        let _ = CloseHandle(snap);
                        return (None, None, None);
                    }
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
        // 只认唯一候选：多家具名加载时无法确定实际插帧方，保持未知不猜。
        let fg_module = match (fg_dlss, fg_fsr, fg_xess) {
            (true, false, false) => Some(FgModule::Dlss),
            (false, true, false) => Some(FgModule::Fsr),
            (false, false, true) => Some(FgModule::Xess),
            _ => None,
        };
        (
            classify_modules(has_vulkan, has_d3d12, has_d3d11, has_d3d9, has_opengl),
            renderer_api,
            fg_module,
        )
    }
}

/// 读取模块名，不读取目标内存内容。
fn module_name(entry: &MODULEENTRY32W) -> String {
    let len = entry
        .szModule
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(entry.szModule.len());
    String::from_utf16_lossy(&entry.szModule[..len]).to_lowercase()
}

/// 读取公开 exe 路径和少量已知配置；失败不伪造 API 或 FG 状态。
fn scan_install_dir(pid: u32) -> Option<InstallEvidence> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() || h == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut buf = vec![0u16; 32_768];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len);
        let started = process_start_time(h);
        let _ = CloseHandle(h);
        if ok == 0 || len == 0 {
            return None;
        }
        let exe = String::from_utf16_lossy(&buf[..len as usize]);
        Some(scan_dir_evidence(Path::new(&exe).parent()?, pid, started))
    }
}

/// 读取目标进程创建时间，用来拒绝上一次进程遗留的同 PID 状态文件。
fn process_start_time(handle: HANDLE) -> Option<SystemTime> {
    let mut creation = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let mut exit = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let mut kernel = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let mut user = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let ok = unsafe {
        GetProcessTimes(
            handle,
            &mut creation,
            &mut exit,
            &mut kernel,
            &mut user,
        )
    };
    if ok == 0 {
        return None;
    }
    let ticks = (u64::from(creation.dwHighDateTime) << 32) | u64::from(creation.dwLowDateTime);
    // FILETIME 以 1601-01-01 起的 100ns 计数；换算为 SystemTime 时保留亚秒精度。
    const EPOCH_DIFF_TICKS: u64 = 11_644_473_600 * 10_000_000;
    let unix_ticks = ticks.checked_sub(EPOCH_DIFF_TICKS)?;
    Some(
        UNIX_EPOCH
            + Duration::from_secs(unix_ticks / 10_000_000)
            + Duration::from_nanos((unix_ticks % 10_000_000) * 100),
    )
}

/// 分别收集部署候选及已知配置，不让文件枚举失败抹掉可读配置。
fn scan_dir_evidence(dir: &Path, pid: u32, started: Option<SystemTime>) -> InstallEvidence {
    let mut names = HashSet::new();
    // 目录枚举是独立的部署通道；枚举失败不能挡住已知配置路径的读取。
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries {
            let Ok(entry) = entry else { continue };
            names.insert(entry.file_name().to_string_lossy().to_lowercase());
        }
    }
    let config = scan_vodka_config(dir, &names).or_else(|| scan_parent_fg_config(dir));
    let mut evidence = install_evidence(&names, config);
    let now = SystemTime::now();
    evidence.runtime_fg = read_rtx_encore_status(dir, pid, started, now)
        .or_else(|| read_rtx_mfg_status(dir, pid, started, now));
    evidence
}

/// 部署候选与配置互不补全；无配置保持未知，明确的 0 不会被 SDK 存在覆盖。
fn install_evidence(
    names: &HashSet<String>,
    config: Option<(FgConfig, Option<&'static str>)>,
) -> InstallEvidence {
    let (config, source) = config.unwrap_or_default();
    InstallEvidence {
        deployment_candidates: classify_install_dir(names),
        config,
        config_source: source,
        runtime_fg: None,
    }
}

/// 状态文件只能来自本次进程启动之后（或拿不到启动时间时在有效期内）；
/// 模组只在状态变化时写文件，所以有进程启动时间时不再额外要求固定年龄。
fn status_file_is_fresh(
    metadata: &std::fs::Metadata,
    process_started: Option<SystemTime>,
    now: SystemTime,
) -> bool {
    let Ok(modified) = metadata.modified() else {
        return false;
    };
    match process_started {
        Some(started) => started
            .duration_since(modified)
            .map_or(true, |older_than_start| {
                older_than_start <= RTX_STATUS_START_SLOP
            }),
        None => now
            .duration_since(modified)
            .is_ok_and(|age| age <= RTX_STATUS_MAX_AGE),
    }
}

/// 读取 exe 目录下的固定小型状态文件；过大、过期或不可读时返回 None。
fn read_status_file(
    dir: &Path,
    relative: &str,
    process_started: Option<SystemTime>,
    now: SystemTime,
) -> Option<String> {
    let path = dir.join(relative);
    let metadata = std::fs::metadata(&path).ok()?;
    if !metadata.is_file()
        || metadata.len() > MAX_STATUS_BYTES
        || !status_file_is_fresh(&metadata, process_started, now)
    {
        return None;
    }
    std::fs::read_to_string(&path).ok()
}

/// 读取已知模组状态文件（仅目标 exe 目录下的固定小文件），校验 PID、活动状态与新鲜度。
/// 模组只在状态变化时写文件，所以有进程启动时间时只要求文件不早于本次进程启动。
fn read_rtx_encore_status(
    dir: &Path,
    pid: u32,
    process_started: Option<SystemTime>,
    now: SystemTime,
) -> Option<FgModule> {
    let text = read_status_file(dir, RTX_STATUS_RELATIVE, process_started, now)?;
    parse_rtx_encore_status(&text, pid)
}

/// 读取 VODKA / Universal MFG-Unlocker 的状态快照；只接受当前 PID 且已实际应用的 FG。
fn read_rtx_mfg_status(
    dir: &Path,
    pid: u32,
    process_started: Option<SystemTime>,
    now: SystemTime,
) -> Option<FgModule> {
    let text = read_status_file(dir, RTX_MFG_STATUS_FILE, process_started, now)?;
    parse_rtx_mfg_status(&text, pid)
}

/// 解析 Universal MFG-Unlocker 状态：状态里 `appliedFrameGenerationOn=true` 且
/// `activeFrameGeneration` 给出明确技术时才认为 FG 正在生效；pending/none 不猜。
fn parse_rtx_mfg_status(text: &str, pid: u32) -> Option<FgModule> {
    let json: serde_json::Value = serde_json::from_str(text).ok()?;
    if json.get("pid")?.as_u64()? != u64::from(pid) {
        return None;
    }
    let applied = json
        .get("appliedFrameGenerationOn")
        .and_then(serde_json::Value::as_bool);
    let game_on = json
        .get("gameFrameGenerationOn")
        .and_then(serde_json::Value::as_bool);
    if applied != Some(true) && !(applied.is_none() && game_on == Some(true)) {
        return None;
    }
    let active = json
        .get("activeFrameGeneration")?
        .as_str()?
        .trim()
        .to_ascii_lowercase();
    match active.as_str() {
        "dlss" | "dlssg" | "dlss-g" | "dlss_fg" | "dlss-fg" | "dlss fg" => Some(FgModule::Dlss),
        "fsr" | "fsrfg" | "fsr-fg" | "fsr fg" | "fsr3" => Some(FgModule::Fsr),
        "xess" | "xefg" | "xess-fg" | "xess fg" => Some(FgModule::Xess),
        _ => None,
    }
}

/// 解析状态 JSON：只认当前 PID 且 `frameGeneration.state=active` 的明确 provider。
/// waiting/off/其他 PID/未知 provider 均保持未知，不把等待中的原生 DLL 当实际 FG。
fn parse_rtx_encore_status(text: &str, pid: u32) -> Option<FgModule> {
    let json: serde_json::Value = serde_json::from_str(text).ok()?;
    if json.get("state")?.as_str()? != "running" {
        return None;
    }
    if json.pointer("/process/id")?.as_u64()? != u64::from(pid) {
        return None;
    }
    let fg = json.get("frameGeneration")?;
    if !fg
        .get("state")?
        .as_str()?
        .eq_ignore_ascii_case("active")
    {
        return None;
    }
    match fg.get("provider")?.as_str()?.to_ascii_lowercase().as_str() {
        "xefg" | "xess" | "xess-fg" => Some(FgModule::Xess),
        "dlssg" | "dlss" => Some(FgModule::Dlss),
        "fsr" | "fsrfg" | "fsr3" => Some(FgModule::Fsr),
        _ => None,
    }
}

/// 只读已知小型配置文件，不递归扫描游戏内容，也不跟踪运行时内存。
fn read_config(path: &Path) -> Option<String> {
    let metadata = std::fs::metadata(path).ok()?;
    if !metadata.is_file() || metadata.len() > MAX_CONFIG_BYTES {
        return None;
    }
    std::fs::read_to_string(path).ok()
}

/// VODKA 的 `settings.ini` 在自身 exe 目录，键名通用；仅在目录内存在 `vodka.exe` 时读取，
/// 避免把其他程序的同名配置误当成游戏开关。存在但不可读同样记作未知。
fn scan_vodka_config(
    dir: &Path,
    names: &HashSet<String>,
) -> Option<(FgConfig, Option<&'static str>)> {
    if !names.contains("vodka.exe") {
        return None;
    }
    let path = dir.join("settings.ini");
    path.exists().then(|| {
        let config = read_config(&path)
            .map(|text| parse_vodka_config(&text))
            .unwrap_or_default();
        (config, Some("vodka settings.ini"))
    })
}

/// 查找 exe 目录及上方两层中的 Longshot 游戏开关，最近配置优先（包括关闭或无效）。
/// 同层/父层模组配置只在未发现游戏配置时使用，不能覆盖明确的游戏关闭项。
fn scan_parent_fg_config(dir: &Path) -> Option<(FgConfig, Option<&'static str>)> {
    let layers = dir.ancestors().take(3).map(|d| {
        let load = |name: &str, parse: fn(&str) -> FgConfig| {
            let path = d.join(name);
            // 存在但不可读同样是未知，不退回祖先旧设置或 SDK 候选。
            path.exists()
                .then(|| read_config(&path).map(|s| parse(&s)).unwrap_or_default())
        };
        let game = load("longshot_options.ini", parse_longshot_config);
        let mod_config = if game.is_none() {
            load("dlssg_sm86.ini", parse_sm86_config)
        } else {
            None
        };
        (game, mod_config)
    });
    choose_parent_fg_config(layers)
}

/// 纯配置层选择：输入从近到远，游戏开关优先；无效的最近文件仍阻止旧文件兜底。
fn choose_parent_fg_config(
    layers: impl IntoIterator<Item = (Option<FgConfig>, Option<FgConfig>)>,
) -> Option<(FgConfig, Option<&'static str>)> {
    let mut nearest_mod = None;
    for (game, mod_config) in layers {
        if let Some(config) = game {
            return Some((config, Some("longshot_options.ini")));
        }
        if nearest_mod.is_none() {
            nearest_mod = mod_config.map(|config| (config, Some("dlssg_sm86.ini")));
        }
    }
    nearest_mod
}

/// 安装目录只报告部署类型候选；单家 SDK、模组目录和代理 DLL 均不表示实际开启。
fn classify_install_dir(names: &HashSet<String>) -> Vec<&'static str> {
    let has = |n: &str| names.contains(n);
    let mut candidates = Vec::new();
    if has("nvngx_dlssg.dll") || has("sl.dlss_g.dll") {
        candidates.push("DLSS FG SDK");
    }
    if has("amd_fidelityfx_framegeneration_dx12.dll") {
        candidates.push("FSR FG SDK");
    }
    if has("libxess_fg.dll") {
        candidates.push("XeSS FG SDK");
    }
    if has("dlssg_sm86") || has("dlssg_sm86.dll") || has("dlssg_sm86.ini") {
        candidates.push("SM86 mod");
    }
    if has("dlssg_to_fsr3.ini") || has("dlssg_to_fsr3_amd_is_better.dll") {
        candidates.push("DLSSG-to-FSR3 mod");
    }
    if has(".rtx-fg-v3") {
        candidates.push("RTX FG deployment");
    }
    if has("d3d12.dll") {
        candidates.push("D3D12 local DLL");
    }
    if has("vulkan-1.dll") {
        candidates.push("Vulkan local DLL");
    }
    candidates
}

/// 提取最后一个同名 INI 键，支持等号空格、大小写、BOM 与行尾注释。
/// section=None 用于已知 Longshot 文件的唯一键；模组键必须限定明确节名。
fn ini_value<'a>(text: &'a str, section: Option<&str>, key: &str) -> Option<&'a str> {
    let mut current_section = "";
    let mut value = None;
    for raw in text.lines() {
        let line = raw.trim().trim_start_matches('\u{feff}');
        let end = [line.find(';'), line.find('#'), line.find("//")]
            .into_iter()
            .flatten()
            .min()
            .unwrap_or(line.len());
        let line = line[..end].trim();
        if line.starts_with('[') && line.ends_with(']') {
            current_section = line[1..line.len() - 1].trim();
            continue;
        }
        let Some((name, val)) = line.split_once('=') else {
            continue;
        };
        if name.trim().eq_ignore_ascii_case(key)
            && section.is_none_or(|s| current_section.eq_ignore_ascii_case(s))
        {
            // 保留空值/无效值，避免被上一条开启配置掩盖。
            value = Some(val.trim());
        }
    }
    value
}

/// 解析 VODKA `settings.ini`：`frame_generation = 2x/off` 是帧生成开关，
/// `frame_generator = dlss/fsr/xess` 是技术选择；未知值保持未知，不默认成 DLSS。
fn parse_vodka_config(text: &str) -> FgConfig {
    let enabled = match ini_value(text, None, "frame_generation")
        .map(|value| value.trim().to_ascii_lowercase())
    {
        None => None,
        Some(value) => match value.as_str() {
            "off" | "0" | "1x" | "none" | "disabled" | "false" => Some(false),
            "on" | "true" => Some(true),
            other => other
                .strip_suffix('x')
                .unwrap_or(other)
                .parse::<f32>()
                .ok()
                .and_then(|multiplier| (multiplier >= 0.0).then_some(multiplier > 1.0)),
        },
    };
    let selected_type = ini_value(text, None, "frame_generator")
        .map(|value| value.trim().to_ascii_lowercase())
        .and_then(|value| match value.as_str() {
            "dlss" | "dlssg" | "dlss-g" | "dlss_fg" | "dlss-fg" | "dlss fg" => Some("DLSS FG"),
            "fsr" | "fsrfg" | "fsr-fg" | "fsr fg" | "fsr3" => Some("FSR FG"),
            "xess" | "xefg" | "xess-fg" | "xess fg" => Some("XeSS FG"),
            _ => None,
        });
    FgConfig {
        enabled,
        selected_type,
    }
}

/// 解析 Longshot 的明确开关和已有技术选择编码，未知编码不猜。
fn parse_longshot_config(text: &str) -> FgConfig {
    let enabled = ini_value(text, None, "frame_generation")
        .and_then(|v| v.parse::<u32>().ok())
        .map(|n| n > 0);
    // 仅映射已有明确格式的 0/1，不将缺失、负数或新 selector 当 FSR。
    let selected_type = match ini_value(text, None, "frame_generation_by") {
        Some("0") => Some("DLSS FG"),
        Some("1") => Some("FSR FG"),
        _ => None,
    };
    FgConfig {
        enabled,
        selected_type,
    }
}

/// 本机 SM86 配置明确提供 [General] Enabled 与 [FrameGeneration] Engine。
/// Enabled 是模组开关；Engine 与实际 SDK 文件可能不同，不能由文件名覆盖。
fn parse_sm86_config(text: &str) -> FgConfig {
    let enabled = match ini_value(text, Some("General"), "Enabled") {
        Some("0") => Some(false),
        Some("1") => Some(true),
        _ => None,
    };
    let selected_type = ini_value(text, Some("FrameGeneration"), "Engine").and_then(|v| {
        if v.eq_ignore_ascii_case("DLSS") {
            Some("DLSS FG")
        } else if v.eq_ignore_ascii_case("XeSS") {
            Some("XeSS FG")
        } else {
            None
        }
    });
    FgConfig {
        enabled,
        selected_type,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(names: &[&str]) -> HashSet<String> {
        names.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn mixed_modules_are_not_a_render_backend() {
        assert_eq!(classify_modules(false, true, true, false, true), None);
        assert_eq!(classify_modules(false, true, true, false, false), None);
        assert_eq!(classify_modules(true, false, true, false, false), None);
        assert_eq!(classify_modules(true, true, false, false, false), None);
        assert_eq!(classify_modules(false, false, false, false, false), None);
    }

    #[test]
    fn single_module_is_only_fallback_evidence() {
        assert_eq!(
            classify_modules(false, true, false, false, false),
            Some("DX12")
        );
        assert_eq!(
            classify_modules(false, false, true, false, false),
            Some("DX11")
        );
        assert_eq!(
            classify_modules(false, false, false, true, false),
            Some("DX9")
        );
        assert_eq!(
            classify_modules(true, false, false, false, false),
            Some("Vulkan")
        );
        assert_eq!(
            classify_modules(false, false, false, false, true),
            Some("OpenGL")
        );
    }

    #[test]
    fn runtime_precedes_modules_and_mixed_fallback_is_unknown_or_dxgi() {
        let dx12 = RuntimeHits {
            d3d12: true,
            d3d11: true,
            ..Default::default()
        };
        assert_eq!(select_api(dx12, Some("DX11")), None);
        assert_eq!(
            select_api(
                RuntimeHits {
                    present: true,
                    ..dx12
                },
                Some("DX11")
            ),
            Some("DXGI")
        );
        assert_eq!(
            select_api(
                RuntimeHits {
                    d3d12: true,
                    ..Default::default()
                },
                None
            ),
            Some("DX12")
        );
        let dx11 = RuntimeHits {
            d3d11: true,
            ..Default::default()
        };
        assert_eq!(select_api(dx11, Some("DX12")), Some("DX11"));
        assert_eq!(select_api(RuntimeHits::default(), None), None);
        let present = RuntimeHits {
            present: true,
            ..Default::default()
        };
        assert_eq!(select_api(present, None), Some("DXGI"));
        let conflict = RuntimeHits {
            d3d11: true,
            d3d9: true,
            ..Default::default()
        };
        assert_eq!(select_api(conflict, Some("DX11")), None);
        assert_eq!(
            select_api(
                RuntimeHits {
                    present: true,
                    ..conflict
                },
                None
            ),
            Some("DXGI")
        );
    }

    #[test]
    fn explicit_longshot_vulkan_renderer_wins_over_auxiliary_d3d12_activity() {
        let module_api = classify_modules(true, true, true, false, false);
        assert_eq!(
            module_api, None,
            "generic Vulkan+D3D modules remain ambiguous"
        );
        let renderer_api = explicit_renderer_api("longshot_vk.dll");
        assert_eq!(renderer_api, Some("Vulkan"));
        assert_eq!(explicit_renderer_api("vulkan-1.dll"), None);

        // Longshot's Vulkan renderer uses NGX/D3D interop; those D3D runtime events
        // must not relabel the explicitly identified primary renderer as DX12.
        let hits = RuntimeHits {
            d3d12: true,
            d3d11: true,
            present: true,
            ..Default::default()
        };
        assert_eq!(
            select_api_with_renderer(hits, module_api, renderer_api),
            Some("Vulkan")
        );
        // Without the exact renderer marker, keep existing conservative mixed-API behavior.
        assert_eq!(
            select_api_with_renderer(hits, module_api, None),
            Some("DXGI")
        );
    }

    #[test]
    fn all_disk_sdks_are_only_deployment_candidates() {
        let names = set(&[
            "d3d12.dll",
            "vulkan-1.dll",
            "nvngx_dlssg.dll",
            "sl.dlss_g.dll",
            "amd_fidelityfx_framegeneration_dx12.dll",
            "libxess_fg.dll",
            "dlssg_sm86",
            ".rtx-fg-v3",
        ]);
        let evidence = install_evidence(&names, None);
        assert!(evidence.deployment_candidates.contains(&"DLSS FG SDK"));
        assert!(evidence.deployment_candidates.contains(&"FSR FG SDK"));
        assert!(evidence.deployment_candidates.contains(&"XeSS FG SDK"));
        assert_eq!(select_api(RuntimeHits::default(), None), None);
        assert_eq!(evidence.config.enabled, None);
        assert_eq!(evidence.config.enabled_type(), None);
        assert!(classify_install_dir(&set(&["nvngx_dlss.dll", "game.exe"])).is_empty());
    }

    #[test]
    fn parent_game_zero_overrides_disk_sdks_and_local_mod_on() {
        let game_off = parse_longshot_config("frame_generation = 0\nframe_generation_by=0");
        let mod_on = parse_sm86_config("[General]\nEnabled=1\n[FrameGeneration]\nEngine=XeSS");
        // exe/bin 层只有模组；父目录 Longshot 关闭是已知游戏设置，不能被模组覆盖。
        let selected = choose_parent_fg_config([(None, Some(mod_on)), (Some(game_off), None)]);
        assert_eq!(selected, Some((game_off, Some("longshot_options.ini"))));
        let evidence = install_evidence(
            &set(&[
                "nvngx_dlssg.dll",
                "libxess_fg.dll",
                "amd_fidelityfx_framegeneration_dx12.dll",
                "d3d12.dll",
            ]),
            selected,
        );
        assert_eq!(evidence.config.enabled, Some(false));
        assert_eq!(evidence.config.enabled_type(), None);
        // 最近文件键无效不能退回父目录开启项；只有模组时选最近模组。
        let unknown = FgConfig::default();
        assert_eq!(
            choose_parent_fg_config([(Some(unknown), None), (Some(game_off), None)]),
            Some((unknown, Some("longshot_options.ini")))
        );
        assert_eq!(
            choose_parent_fg_config([(None, Some(mod_on)), (None, Some(game_off))]),
            Some((mod_on, Some("dlssg_sm86.ini")))
        );
    }

    #[test]
    fn public_unknown_targets_do_not_use_global_runtime_hits() {
        for pid in [None, Some(0), Some(std::process::id())] {
            assert_eq!(detect(pid), None);
            assert_eq!(fg_enabled(pid), None);
            assert!(fg_signal(pid).is_none());
        }
    }

    #[test]
    fn longshot_equals_whitespace_comments_and_disabled_override() {
        let text = "\u{feff}; frame_generation=9\n[Graphics]\n frame_generation = 4 ; 倍率\n frame_generation_by = 0 # 方法\n";
        let config = parse_longshot_config(text);
        assert_eq!(config.enabled, Some(true));
        assert_eq!(config.enabled_type(), Some("DLSS FG"));
        let disabled = parse_longshot_config(
            "frame_generation=4\nframe_generation = 0 // 关闭\nframe_generation_by=0",
        );
        assert_eq!(disabled.enabled, Some(false));
        assert_eq!(disabled.enabled_type(), None);
    }

    #[test]
    fn unknown_or_missing_selector_never_defaults_to_fsr() {
        for selector in ["", "2", "99", "-1", "banana"] {
            let config = parse_longshot_config(&format!(
                "frame_generation=2\nframe_generation_by={selector}"
            ));
            assert_eq!(config.enabled, Some(true));
            assert_eq!(config.enabled_type(), None);
        }
        assert_eq!(
            parse_longshot_config("frame_generation=2").enabled_type(),
            None
        );
        assert_eq!(
            parse_longshot_config("frame_generation=2\nframe_generation_by=1").enabled_type(),
            Some("FSR FG")
        );
    }

    #[test]
    fn invalid_or_missing_switch_is_unknown_not_an_implicit_zero() {
        for text in [
            "frame_generation_by=0",
            "frame_generation=garbage",
            "frame_generation=",
            "frame_generation=-1",
            "frame_generation=2\nframe_generation=",
        ] {
            assert_eq!(parse_longshot_config(text).enabled, None);
            assert_eq!(parse_longshot_config(text).enabled_type(), None);
        }
    }

    #[test]
    fn sm86_engine_selection_overrides_dll_brand_and_honors_sections() {
        let text = "[General]\n Enabled = 1 ; 模组开关\n[FrameGeneration]\n Engine = XeSS # 技术\n[Other]\nEnabled=0\nEngine=DLSS";
        let config = parse_sm86_config(text);
        assert_eq!(config.enabled, Some(true));
        assert_eq!(config.enabled_type(), Some("XeSS FG"));
        assert_eq!(
            parse_sm86_config("[general]\nenabled=1\n[framegeneration]\nengine=dlss")
                .enabled_type(),
            Some("DLSS FG")
        );
        assert_eq!(
            parse_sm86_config("[Other]\nEnabled=1\nEngine=XeSS").enabled,
            None
        );
    }

    #[test]
    fn sm86_disabled_and_invalid_switches_do_not_enable_fg() {
        let off =
            parse_sm86_config("[General]\nEnabled=1\nEnabled = 0\n[FrameGeneration]\nEngine=XeSS");
        assert_eq!(off.enabled, Some(false));
        assert_eq!(off.enabled_type(), None);
        for switch in ["", "2", "-1", "unknown"] {
            let cfg = parse_sm86_config(&format!(
                "[General]\nEnabled={switch}\n[FrameGeneration]\nEngine=DLSS"
            ));
            assert_eq!(cfg.enabled, None);
            assert_eq!(cfg.enabled_type(), None);
        }
        for engine in ["", "FSR", "Auto", "NewEngine"] {
            let cfg = parse_sm86_config(&format!(
                "[General]\nEnabled=1\n[FrameGeneration]\nEngine={engine}"
            ));
            assert_eq!(cfg.enabled, Some(true));
            assert_eq!(cfg.enabled_type(), None);
        }
    }

    #[test]
    fn vodka_settings_select_dlss_fg_and_reject_unknown_or_off() {
        let text = "# VODKA settings.ini\nupscaler = dlss\nupscaler_mode = quality\nframe_generator = dlss\nframe_generation = 2x\nreflex = on\n";
        let config = parse_vodka_config(text);
        assert_eq!(config.enabled, Some(true));
        assert_eq!(config.enabled_type(), Some("DLSS FG"));
        assert_eq!(
            parse_vodka_config("frame_generator = fsr\nframe_generation = 3x").enabled_type(),
            Some("FSR FG")
        );
        assert_eq!(
            parse_vodka_config("frame_generator = xess\nframe_generation = 2x").enabled_type(),
            Some("XeSS FG")
        );
        for off in ["off", "0", "1x", "none", "disabled", "false"] {
            let cfg = parse_vodka_config(&format!(
                "frame_generator = dlss\nframe_generation = {off}"
            ));
            assert_eq!(cfg.enabled, Some(false), "{off}");
            assert_eq!(cfg.enabled_type(), None, "{off}");
        }
        for value in ["", "garbage", "-1x"] {
            let cfg = parse_vodka_config(&format!(
                "frame_generator = dlss\nframe_generation = {value}"
            ));
            assert_eq!(cfg.enabled, None, "{value}");
            assert_eq!(cfg.enabled_type(), None, "{value}");
        }
        let unknown = parse_vodka_config("frame_generator = future\nframe_generation = 2x");
        assert_eq!(unknown.enabled, Some(true));
        assert_eq!(unknown.enabled_type(), None);
        assert_eq!(parse_vodka_config("upscaler = dlss").enabled_type(), None);
    }

    #[test]
    fn vodka_settings_require_vodka_exe_in_same_directory() {
        let dir = std::env::temp_dir().join(format!("nanostat-vodka-cfg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("settings.ini"),
            "frame_generator = dlss\nframe_generation = 2x\n",
        )
        .unwrap();
        assert!(scan_vodka_config(&dir, &set(&["settings.ini"])).is_none());
        let selected = scan_vodka_config(&dir, &set(&["settings.ini", "vodka.exe"]))
            .expect("vodka settings should be read");
        assert_eq!(selected.0.enabled_type(), Some("DLSS FG"));
        assert_eq!(selected.1, Some("vodka settings.ini"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rtx_mfg_status_requires_matching_pid_and_applied_active_dlss() {
        let active = r#"{"pid":42,"route":"external","appliedFrameGenerationOn":true,"gameFrameGenerationOn":true,"activeFrameGeneration":"dlss"}"#;
        assert_eq!(parse_rtx_mfg_status(active, 42), Some(FgModule::Dlss));
        assert_eq!(parse_rtx_mfg_status(active, 43), None);
        assert_eq!(
            parse_rtx_mfg_status(
                r#"{"pid":42,"route":"pending","appliedFrameGenerationOn":false,"gameFrameGenerationOn":false,"activeFrameGeneration":"none"}"#,
                42
            ),
            None
        );
        assert_eq!(
            parse_rtx_mfg_status(
                r#"{"pid":42,"appliedFrameGenerationOn":true,"gameFrameGenerationOn":true,"activeFrameGeneration":"fsr"}"#,
                42
            ),
            Some(FgModule::Fsr)
        );
        assert_eq!(
            parse_rtx_mfg_status(
                r#"{"pid":42,"appliedFrameGenerationOn":true,"gameFrameGenerationOn":true,"activeFrameGeneration":"future-fg"}"#,
                42
            ),
            None
        );
        assert_eq!(
            parse_rtx_mfg_status(
                r#"{"pid":42,"appliedFrameGenerationOn":false,"gameFrameGenerationOn":true,"activeFrameGeneration":"dlss"}"#,
                42
            ),
            None
        );
        assert_eq!(parse_rtx_mfg_status("not json", 42), None);
    }

    #[test]
    fn rtx_mfg_status_is_scoped_to_exe_dir_pid_and_freshness() {
        let dir = std::env::temp_dir().join(format!("nanostat-mfg-status-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let status = dir.join(RTX_MFG_STATUS_FILE);
        std::fs::write(
            &status,
            r#"{"pid":77,"route":"external","appliedFrameGenerationOn":true,"gameFrameGenerationOn":true,"activeFrameGeneration":"dlss"}"#,
        )
        .unwrap();
        let now = SystemTime::now();
        let started = now - Duration::from_secs(1);
        assert_eq!(
            read_rtx_mfg_status(&dir, 77, Some(started), now),
            Some(FgModule::Dlss)
        );
        assert_eq!(read_rtx_mfg_status(&dir, 78, Some(started), now), None);
        assert_eq!(
            read_rtx_mfg_status(&dir, 77, Some(now + Duration::from_secs(10)), now),
            None
        );
        assert_eq!(
            read_rtx_mfg_status(&dir, 77, None, now + RTX_STATUS_MAX_AGE + Duration::from_secs(1)),
            None
        );
        let evidence = scan_dir_evidence(&dir, 77, Some(started));
        assert_eq!(evidence.runtime_fg, Some(FgModule::Dlss));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fg_type_prefers_explicit_displayed_marker() {
        assert_eq!(
            select_fg_type(
                Some("AMD AFMF"),
                Some(("XeSS FG", FgEvidence::Config))
            ),
            Some("AMD AFMF".into())
        );
    }

    #[test]
    fn fg_type_uses_enabled_config_when_displayed_marker_missing() {
        assert_eq!(
            select_fg_type(None, Some(("XeSS FG", FgEvidence::Config))),
            Some("XeSS FG".into())
        );
        assert_eq!(
            select_fg_type(None, Some(("DLSS FG", FgEvidence::Config))),
            Some("DLSS FG".into())
        );
        assert_eq!(
            select_fg_type(None, Some(("XeSS FG", FgEvidence::Runtime))),
            Some("XeSS FG".into())
        );
    }

    #[test]
    fn runtime_status_requires_matching_pid_running_and_active_provider() {
        let active = r#"{"state":"running","process":{"id":42},"frameGeneration":{"state":"active","provider":"xefg"}}"#;
        assert_eq!(parse_rtx_encore_status(active, 42), Some(FgModule::Xess));
        assert_eq!(parse_rtx_encore_status(active, 43), None);
        let waiting = active.replace("active", "waiting");
        assert_eq!(parse_rtx_encore_status(&waiting, 42), None);
        let not_running = active.replace("running", "stopped");
        assert_eq!(parse_rtx_encore_status(&not_running, 42), None);
        let unknown = active.replace("xefg", "future-fg");
        assert_eq!(parse_rtx_encore_status(&unknown, 42), None);
        assert_eq!(parse_rtx_encore_status("not json", 42), None);
    }

    #[test]
    fn runtime_status_is_scoped_to_exe_dir_pid_and_freshness() {
        let dir = std::env::temp_dir().join(format!(
            "nanostat-rtx-status-{}",
            std::process::id()
        ));
        let logs = dir.join("rtx-encore-logs");
        std::fs::create_dir_all(&logs).unwrap();
        let status = logs.join("rtx-encore-status.json");
        std::fs::write(
            &status,
            r#"{"state":"running","process":{"id":77},"frameGeneration":{"state":"active","provider":"xefg"}}"#,
        )
        .unwrap();
        let now = SystemTime::now();
        let started = now - Duration::from_secs(1);
        assert_eq!(
            read_rtx_encore_status(&dir, 77, Some(started), now),
            Some(FgModule::Xess)
        );
        assert_eq!(read_rtx_encore_status(&dir, 78, Some(started), now), None);
        // 文件早于本次进程启动：是旧进程遗留的同 PID 状态，不能沿用。
        assert_eq!(
            read_rtx_encore_status(&dir, 77, Some(now + Duration::from_secs(10)), now),
            None
        );
        // 旧状态即使同名同 PID 也必须有进程启动时间兜底；单独按年龄兜底时过期即拒绝。
        assert_eq!(read_rtx_encore_status(&dir, 77, None, now), Some(FgModule::Xess));
        assert_eq!(
            read_rtx_encore_status(&dir, 77, None, now + RTX_STATUS_MAX_AGE + Duration::from_secs(1)),
            None
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn process_start_time_and_exe_dir_scan_use_the_same_clock() {
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, std::process::id()) };
        assert!(!handle.is_null() && handle != INVALID_HANDLE_VALUE);
        let started = process_start_time(handle).expect("current process start time");
        let _ = unsafe { CloseHandle(handle) };
        let age = SystemTime::now()
            .duration_since(started)
            .expect("process start must not be in the future");
        assert!(age < Duration::from_secs(120), "unexpected start age {age:?}");

        let dir = std::env::temp_dir().join(format!(
            "nanostat-rtx-scan-{}",
            std::process::id()
        ));
        let logs = dir.join("rtx-encore-logs");
        std::fs::create_dir_all(&logs).unwrap();
        std::fs::write(
            logs.join("rtx-encore-status.json"),
            format!(
                r#"{{"state":"running","process":{{"id":{}}},"frameGeneration":{{"state":"active","provider":"xefg"}}}}"#,
                std::process::id()
            ),
        )
        .unwrap();
        let evidence = scan_dir_evidence(&dir, std::process::id(), Some(started));
        assert_eq!(evidence.runtime_fg, Some(FgModule::Xess));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn active_runtime_status_overrides_game_off_and_conflicting_modules() {
        let off = parse_longshot_config("frame_generation=0\nframe_generation_by=0");
        assert_eq!(
            choose_fg_evidence(Some(FgModule::Xess), off, Some(FgModule::Dlss)),
            Some((FgModule::Xess, FgEvidence::Runtime))
        );
        // 没有活动状态时仍保持原规则：配置关闭不报运行库，配置开启优先于模块。
        let config_on = parse_longshot_config("frame_generation=2\nframe_generation_by=1");
        assert_eq!(
            choose_fg_evidence(None, config_on, Some(FgModule::Xess)),
            Some((FgModule::Fsr, FgEvidence::Config))
        );
        assert_eq!(
            choose_fg_evidence(None, FgConfig::default(), Some(FgModule::Xess)),
            Some((FgModule::Xess, FgEvidence::Module))
        );
    }

    #[test]
    fn fg_type_does_not_guess_from_preloaded_modules() {
        assert_eq!(
            select_fg_type(None, Some(("DLSS FG", FgEvidence::Module))),
            None
        );
        assert_eq!(select_fg_type(None, None), None);
    }

    #[test]
    fn same_pid_cache_refreshes_success_disabled_and_unknown() {
        let now = Instant::now();
        let mut cache = ProbeCache::default();
        assert!(cache.due(42, now));
        let snapshot = |text: &str| Snapshot {
            module_api: None,
            renderer_api: None,
            fg_module: None,
            install: Some(InstallEvidence {
                config: parse_longshot_config(text),
                ..Default::default()
            }),
        };
        cache.store(
            42,
            now,
            snapshot("frame_generation=2\nframe_generation_by=0"),
        );
        assert!(!cache.due(42, now + Duration::from_secs(1)));
        assert!(cache.due(42, now + REFRESH_INTERVAL));
        let later = now + REFRESH_INTERVAL;
        cache.store(
            42,
            later,
            snapshot("frame_generation=0\nframe_generation_by=0"),
        );
        assert_eq!(
            cache.snapshot.install.as_ref().unwrap().config.enabled,
            Some(false)
        );
        assert!(cache.due(42, later + REFRESH_INTERVAL));
        cache.store(
            42,
            later + REFRESH_INTERVAL,
            snapshot("frame_generation=3\nframe_generation_by=1"),
        );
        assert_eq!(
            cache
                .snapshot
                .install
                .as_ref()
                .unwrap()
                .config
                .enabled_type(),
            Some("FSR FG")
        );
        cache.store(42, later + REFRESH_INTERVAL, Snapshot::default());
        assert!(cache.due(42, later + REFRESH_INTERVAL * 2));
        assert!(cache.due(43, later + REFRESH_INTERVAL));
    }

    #[test]
    fn render_mode_classifier_accepts_graphics_apis() {
        for api in ["DX9", "DX11", "DX12", "Vulkan", "DXGI", "OpenGL"] {
            assert!(is_render_mode(Some(api)), "{api} should be a render mode");
        }
        for api in [None, Some(""), Some("  "), Some("D3D"), Some("Mantle")] {
            assert!(!is_render_mode(api), "{api:?} should not be a render mode");
        }
    }
}
