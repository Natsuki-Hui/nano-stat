//! Process-local native collector lifecycle; shutdown only touches resources held by this process.
//! Normal-mode startup may reap strictly named sessions of confirmed-dead legacy owners.
//! Hardware-only mode never enumerates or reaps legacy ETW sessions.
//! Call start before polling hardware; join/stop polling threads before shutdown.

use crate::hardware;
use once_cell::sync::Lazy;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

// Only an explicitly assembled runtime payload is eligible. A diagnostic rebuild
// under the source tree must never silently supersede the preserved runtime bridge.
const BRIDGE_PATHS: &[&str] = &["lhm-bridge.exe"];
const PRESENTMON_PATHS: &[&str] = &["tools/PresentMon-2.6.0-x64.exe"];

/// Configuration/launch information, not a promise that optional sensors or ETW samples exist.
#[derive(Debug, Clone, Default)]
pub struct RuntimeInfo {
    /// Our resolved bridge child was successfully created; sensor readiness is separate.
    pub bridge_available: bool,
    /// The fixed-size/SHA-256-verified resource was accepted by the original controller.
    pub presentmon_configured: bool,
    /// Whether the current process token is elevated; this never requests elevation.
    pub elevated: bool,
    pub notices: Vec<String>,
}

#[derive(Default)]
struct RuntimeState {
    started: bool,
    shutdown: bool,
    config: Option<(PathBuf, bool)>,
    info: RuntimeInfo,
}

static RUNTIME: Lazy<Mutex<RuntimeState>> = Lazy::new(|| Mutex::new(RuntimeState::default()));

/// 启动采集运行时（每进程一次）。
///
/// 参数：`resource_root` 由调用方显式给出的资源根，绝不由 cwd 推断或在 PATH 上搜索；
/// `enable_game_capture` 为 false 时禁用游戏/帧采集（`--hardware-only`）。
/// 返回：含提权状态、桥是否可用、PresentMon 是否配置成功以及若干提示语的 `RuntimeInfo`。
/// 副作用：首次调用会尝试创建 LHM 子进程并初始化运行时钟；仅游戏采集模式回收旧 ETW 并启动新会话。
/// 注意：重复调用是幂等的；以不同资源根/模式再调只记提示、不重配；关闭后再调一律拒绝。
pub fn start(resource_root: &Path, enable_game_capture: bool) -> RuntimeInfo {
    let mut runtime = RUNTIME.lock().unwrap_or_else(|poison| poison.into_inner());
    if runtime.shutdown {
        let mut info = runtime.info.clone();
        info.bridge_available = false;
        info.presentmon_configured = false;
        info.notices
            .push("本原生采集实例已关闭；请重启进程，不会重新启动子进程或 ETW 会话".into());
        return info;
    }
    if runtime.started {
        let mut info = runtime.info.clone();
        if runtime
            .config
            .as_ref()
            .is_some_and(|(root, enabled)| root != resource_root || *enabled != enable_game_capture)
        {
            info.notices
                .push("采集器已启动；忽略不同的资源目录/游戏采集模式，避免重配产生重叠会话".into());
        }
        return info;
    }
    runtime.started = true;
    runtime.config = Some((resource_root.to_path_buf(), enable_game_capture));
    hardware::start_runtime_clock();

    let mut info = RuntimeInfo::default();
    match token_elevated() {
        Ok(elevated) => info.elevated = elevated,
        Err(error) => info.notices.push(error),
    }
    if !info.elevated {
        info.notices.push("当前进程令牌未提升：LHM/ETW 可能因权限不足而缺测；Performance Log Users 权限仍可能允许 ETW。本验证版不发起 UAC、不安装驱动".into());
    }

    let roots = trusted_roots(resource_root, &mut info.notices);
    match find_resource(&roots, BRIDGE_PATHS) {
        Ok(Some(path)) => match hardware::lhm::configure_with_path(&path) {
            Ok(()) => {
                info.bridge_available = true;
                info.notices.push("LHM 子进程已创建，传感器就绪尚未确认；温度/封装功耗依赖预先存在的 PawnIO，缺少时保持 WMI/NVML/空值降级".into());
            }
            Err(error) => info
                .notices
                .push(format!("LHM 不可用：{error}；硬件概览仍可显示")),
        },
        Ok(None) => info.notices.push(
            "可信资源目录及当前 exe 同目录均未找到 LHM bridge；温度/功耗使用原有降级或缺测".into(),
        ),
        Err(error) => info.notices.push(format!("LHM 资源被拒绝：{error}")),
    }
    if hardware::lhm::is_driver_missing() {
        info.notices
            .push("LHM 已报告 PawnIO 缺失；本实例不安装驱动，硬件基础数据继续显示".into());
    }

    // 模式门控在调用回收器之前：硬件模式既不枚举，也不停止旧实例 ETW。
    // 普通模式保留所有失败/部分结果/未知状态，不能把空 stopped 当成“无残留”。
    reap_legacy_sessions(
        enable_game_capture,
        &mut info.notices,
        crate::etw_reap::reap,
    );

    if enable_game_capture {
        hardware::fps::ensure_fps_monitor();
        match find_resource(&roots, PRESENTMON_PATHS) {
            Ok(Some(path)) => match hardware::presentmon::configure_with_path(&path) {
                Ok(()) => info.presentmon_configured = true,
                Err(error) => info.notices.push(format!("PresentMon 不可用：{error}；显示通道保持缺测，不伪造 raw FPS")),
            },
            Ok(None) => info.notices.push("未找到 tools/PresentMon-2.6.0-x64.exe；显示通道保持缺测，原 PID Present 通道独立工作".into()),
            Err(error) => info.notices.push(format!("PresentMon 资源被拒绝：{error}；显示通道保持缺测")),
        }
    } else {
        // settle_fps() normally performs automatic initialization/retry. Latch its original
        // stop_requested flag before the first hardware poll, so disabled really means no ETW.
        hardware::fps::stop_all_trace_sessions();
        if let Err(error) = hardware::presentmon::shutdown() {
            info.notices
                .push(format!("关闭未启用的 PresentMon 控制器时出错：{error}"));
        }
        info.notices
            .push("游戏采集已关闭：不启动 FPS ETW 或 PresentMon；硬件采集不受影响".into());
    }
    runtime.info = info.clone();
    info
}

/// 把开关和报告投递集中到可注入的逻辑层，测试不调用真实采集或 ETW 清理。
fn reap_legacy_sessions(
    enable_game_capture: bool,
    notices: &mut Vec<String>,
    reap: impl FnOnce() -> crate::etw_reap::ReapReport,
) {
    if !enable_game_capture {
        return;
    }
    let report = reap();
    if !report.stopped.is_empty() {
        notices.push(format!(
            "已回收残留 ETW 会话：{}",
            report.stopped.join("、")
        ));
    }
    notices.extend(report.notices);
}

/// Permanently stop only this process's successfully created ETW handles and unique PM session,
/// close this bridge's stdin, and confirm bounded PM/LHM child cleanup. Safe to repeat.
/// Stop/join the caller's hardware polling loop first; no global name/PID cleanup is performed.
pub fn shutdown() -> Result<(), String> {
    let mut runtime = RUNTIME.lock().unwrap_or_else(|poison| poison.into_inner());
    runtime.shutdown = true;
    hardware::fps::stop_all_trace_sessions();
    hardware::fps::set_target_pid(None);
    hardware::presentmon::set_target_pid(None); // signal PM cancellation while LHM is retiring
    let mut errors = Vec::new();
    if let Err(error) = hardware::lhm::shutdown() {
        errors.push(error);
    }
    if let Err(error) = hardware::presentmon::shutdown() {
        errors.push(error);
    }
    runtime.info.bridge_available = false;
    runtime.info.presentmon_configured = false;
    if errors.is_empty() {
        Ok(())
    } else {
        let error = errors.join("；");
        runtime.info.notices.push(error.clone());
        Err(error)
    }
}

/// 收集可用于查找运行时资源的可信根目录。
///
/// 参数：`resource_root` 为调用方显式给出的资源根；`notices` 用于追加拒绝原因提示。
/// 返回：按优先级排列的可信根列表（可能为空）。
/// 注意：相对路径一律拒绝，绝不用工作目录或 PATH 兜底；可执行文件同级目录总会加入候选。
fn trusted_roots(resource_root: &Path, notices: &mut Vec<String>) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    // Reject implicit cwd interpretation; the caller is expected to pass an explicit absolute root.
    if !resource_root.is_absolute() {
        notices.push(
            "资源目录不是绝对路径，已拒绝；仅尝试当前 exe 同目录，不使用工作目录或 PATH".into(),
        );
    } else {
        match resource_root.canonicalize() {
            Ok(root) if root.is_dir() => roots.push(root),
            _ => notices.push("指定可信资源目录缺失或不可读；仅尝试当前 exe 同目录".into()),
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            if let Ok(root) = parent.canonicalize() {
                if root.is_dir() && !roots.contains(&root) {
                    roots.push(root);
                }
            }
        }
    }
    roots
}

/// Canonical containment rejects a tool symlink/junction escaping its caller-approved root.
/// The first existing candidate is definitive: an invalid resource cannot trigger PATH/fallback
/// execution of a similarly named binary. PresentMon performs its own original hash/file lock.
fn find_resource(roots: &[PathBuf], relative_paths: &[&str]) -> Result<Option<PathBuf>, String> {
    for root in roots {
        for relative in relative_paths {
            let candidate = root.join(relative);
            match std::fs::metadata(&candidate) {
                Ok(metadata) => {
                    if !metadata.is_file() {
                        return Err("固定资源位置不是普通文件".into());
                    }
                    let resolved = candidate
                        .canonicalize()
                        .map_err(|_| "固定资源路径不可解析".to_string())?;
                    if !resolved.starts_with(root) {
                        return Err("固定资源经符号链接/junction 越出了可信目录".into());
                    }
                    return Ok(Some(resolved));
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(_) => return Err("固定资源位置不可读或无访问权限".into()),
            }
        }
    }
    Ok(None)
}

/// 查询当前进程令牌是否已提升（管理员）。
///
/// 返回：`Ok(true)` 表示已提升；查询失败时返回错误文本，调用方按“未提升”处理。
/// 副作用：会打开并关闭一个令牌句柄；不发起 UAC，不修改权限。
fn token_elevated() -> Result<bool, String> {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{
        GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
    };
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)
            .map_err(|_| "无法读取当前进程令牌；按未提升处理，不请求 UAC".to_string())?;
        let mut elevation = TOKEN_ELEVATION::default();
        let mut size = 0;
        let queried = GetTokenInformation(
            token,
            TokenElevation,
            Some(&mut elevation as *mut _ as *mut _),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut size,
        );
        let closed = CloseHandle(token);
        queried.map_err(|_| "无法查询令牌提升状态；按未提升处理".to_string())?;
        closed.map_err(|_| "当前进程令牌句柄关闭失败".to_string())?;
        if size as usize != std::mem::size_of::<TOKEN_ELEVATION>() {
            return Err("令牌提升信息长度异常；按未提升处理".into());
        }
        Ok(elevation.TokenIsElevated != 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unpublished_bridge_builds_cannot_replace_runtime_payload() {
        let root = std::env::temp_dir().join(format!(
            "nanostat-bridge-roots-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let root = root.canonicalize().unwrap();
        let publish = root.join("lhm-bridge/bin/Release/net8.0/win-x64/publish");
        std::fs::create_dir_all(&publish).unwrap();
        std::fs::write(publish.join("lhm-bridge.exe"), b"unverified build fixture").unwrap();
        assert_eq!(find_resource(std::slice::from_ref(&root), BRIDGE_PATHS).unwrap(), None);
        let runtime = root.join("lhm-bridge.exe");
        std::fs::write(&runtime, b"assembled runtime fixture").unwrap();
        assert_eq!(
            find_resource(&[root], BRIDGE_PATHS).unwrap(),
            Some(runtime.canonicalize().unwrap())
        );
    }

    #[test]
    fn hardware_only_never_invokes_legacy_reaper() {
        let mut notices = vec!["existing".into()];
        reap_legacy_sessions(false, &mut notices, || {
            panic!("hardware-only must not enumerate or stop ETW")
        });
        assert_eq!(notices, ["existing"]);
    }

    #[test]
    fn normal_mode_keeps_reap_failures_unknowns_and_partial_results() {
        let diagnostics = vec![
            "枚举失败".into(),
            "进程未知".into(),
            "部分结果".into(),
            "停止失败".into(),
        ];
        let mut notices = Vec::new();
        let mut calls = 0;
        reap_legacy_sessions(true, &mut notices, || {
            calls += 1;
            crate::etw_reap::ReapReport {
                stopped: Vec::new(),
                notices: diagnostics.clone(),
            }
        });
        assert_eq!(calls, 1);
        assert_eq!(notices, diagnostics);
        assert!(!notices.iter().any(|notice| notice.contains("已回收")));

        let mut notices = Vec::new();
        reap_legacy_sessions(true, &mut notices, || crate::etw_reap::ReapReport {
            stopped: vec!["NanoStatPM-22292-1-123".into()],
            notices: diagnostics.clone(),
        });
        assert!(notices[0].contains("已回收残留 ETW 会话：NanoStatPM-22292-1-123"));
        assert_eq!(&notices[1..], diagnostics.as_slice());
    }

    /// 回归锁：资源路径必须是固定候选，不允许通过 PATH 或其它工具版本兜底。
    #[test]
    fn fixed_candidates_do_not_search_a_path_or_alternate_tool_version() {
        assert_eq!(BRIDGE_PATHS, ["lhm-bridge.exe"]);
        assert_eq!(PRESENTMON_PATHS, ["tools/PresentMon-2.6.0-x64.exe"]);
        assert!(find_resource(&[], BRIDGE_PATHS).unwrap().is_none());
    }
    /// 验证编译期给出的资源根真实存在，并能解析到固定版本的 PresentMon。
    #[test]
    fn supplied_original_resource_root_is_read_only_and_resolves_exact_pinned_tool() {
        // 资源根是 `native/app`（`tools/PresentMon-…` 与 `lhm-bridge.exe` 所在层），
        // 由 build.rs 直接给出。早先这里从 `NANOSTAT_CORE_SOURCE_ROOT` 再 `../../..`
        // 上溯，会落到盘符根（`D:\`），测试必然失败——那不是资源缺失。
        let root = PathBuf::from(env!("NANOSTAT_CORE_RESOURCE_ROOT"));
        assert!(root.is_dir(), "资源根必须是已存在目录：{}", root.display());
        let path = find_resource(std::slice::from_ref(&root), PRESENTMON_PATHS)
            .unwrap()
            .expect("采集资源树里必须有固定版本的 PresentMon");
        assert!(path.starts_with(&root));
        assert_eq!(path.file_name().unwrap(), "PresentMon-2.6.0-x64.exe");
    }
    /// 只读查询当前令牌提升状态不应失败，也不应改变权限。
    #[test]
    fn current_token_can_be_queried_without_changing_privileges() {
        let _ = token_elevated().expect("read-only token query must be permitted");
    }
}
