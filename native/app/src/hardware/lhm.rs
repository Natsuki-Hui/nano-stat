//! LHM (LibreHardwareMonitor) 桥接模块
//!
//! 管理 lhm-bridge 子进程的生命周期：
//! - 懒启动：首次需要 CPU 温度时才拉起 bridge 子进程
//! - bridge 持续输出 JSON Lines 温度流（每 1 秒一行），本模块后台线程解析缓存
//! - 新桥通过 protocol_version=1 的 sample/initializing/retrying 区分遥测与控制状态。
//! - 旧的无版本 sample / PAWNIO_NOT_INSTALLED 标记只作读取兼容，不证明旧桥来源。
//! - 通信时间与有效数值时间分开；15 秒重试不靠虚构数值保活，遥测仍在 3 秒后过期。
//! - 原生适配层以 60 秒无有效消息为进程看门狗；仅终止本实例持有的子进程。
//!
//! 协议（JSON Lines over stdout）：
//!   {"protocol_version":1,"status":"sample","cpu_temp":55.2,"gpu_temp":null,
//!    "mb_temp":null,"cpu_power":null,"igpu_power":null,"timestamp":1723000000000}
//!   {"protocol_version":1,"status":"retrying","error":"PAWNIO_NOT_INSTALLED","retry_after_ms":15000}

use once_cell::sync::Lazy;
use serde::Deserialize;
use std::io::{BufRead, BufReader};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::FromRawHandle;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::Manager;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, SetHandleInformation, HANDLE, HANDLE_FLAGS, HANDLE_FLAG_INHERIT,
};
use windows::Win32::Security::SECURITY_ATTRIBUTES;
use windows::Win32::System::Pipes::CreatePipe;
use windows::Win32::System::Threading::{
    CreateProcessW, CREATE_NO_WINDOW, PROCESS_CREATION_FLAGS, PROCESS_INFORMATION,
    STARTF_USESTDHANDLES, STARTUPINFOW,
};

/// bridge 输出的温度/功耗快照（与 C# 端字段对应）
#[derive(Debug, Clone, Deserialize)]
struct TempSnapshot {
    #[serde(default)]
    cpu_temp: Option<f32>,
    #[serde(default)]
    gpu_temp: Option<f32>,
    /// 主板温度（协议字段：C# 端会输出，Rust 侧暂无 UI 消费者，保留解析容错）
    #[serde(default)]
    #[allow(dead_code)]
    mb_temp: Option<f32>,
    #[serde(default)]
    cpu_power: Option<f32>,
    /// CPU Graphics/iGPU 功耗，缺少对应传感器时为空
    #[serde(default)]
    igpu_power: Option<f32>,
}

const BRIDGE_COMMUNICATION_TIMEOUT: Duration = Duration::from_secs(60);
const TELEMETRY_MAX_AGE: Duration = Duration::from_secs(3);
const SENSOR_KEYS: [&str; 5] = ["cpu_temp", "gpu_temp", "mb_temp", "cpu_power", "igpu_power"];
const RETRY_ERRORS: [&str; 5] = [
    "PAWNIO_NOT_INSTALLED", "DRIVER_PROBE_FAILED", "INITIALIZATION_FAILED",
    "UPDATE_FAILED", "NO_SENSOR_DATA",
];

#[derive(Debug)]
enum BridgeMessage {
    Sample(TempSnapshot),
    Initializing,
    Retrying(String),
}

/// Reject unrelated diagnostics, malformed controls and unknown protocol versions.
/// Legacy samples are accepted only when they actually name a telemetry key.
fn parse_bridge_message(line: &str) -> Option<BridgeMessage> {
    let value: serde_json::Value = serde_json::from_str(line).ok()?;
    let object = value.as_object()?;
    match object.get("protocol_version") {
        None => {
            if object.contains_key("status") || object.contains_key("retry_after_ms") {
                return None;
            }
            if let Some(error) = object.get("error") {
                return (error.as_str() == Some("PAWNIO_NOT_INSTALLED")
                    && !SENSOR_KEYS.iter().any(|key| object.contains_key(*key)))
                    .then(|| BridgeMessage::Retrying("PAWNIO_NOT_INSTALLED".into()));
            }
            if !SENSOR_KEYS.iter().any(|key| object.contains_key(*key)) {
                return None;
            }
        }
        Some(version) if version.as_u64() == Some(1) => {
            match object.get("status")?.as_str()? {
                "initializing" => {
                    return (!SENSOR_KEYS.iter().any(|key| object.contains_key(*key))
                        && !object.contains_key("error") && !object.contains_key("retry_after_ms"))
                        .then_some(BridgeMessage::Initializing);
                }
                "retrying" => {
                    let error = object.get("error")?.as_str()?;
                    let retry = object.get("retry_after_ms")?.as_u64()?;
                    return (RETRY_ERRORS.contains(&error) && matches!(retry, 0 | 15_000)
                        && !SENSOR_KEYS.iter().any(|key| object.contains_key(*key)))
                        .then(|| BridgeMessage::Retrying(error.into()));
                }
                "sample" => {
                    if !SENSOR_KEYS.iter().all(|key| object.contains_key(*key))
                        || object.get("timestamp")?.as_u64().is_none()
                        || object.contains_key("error") || object.contains_key("retry_after_ms") {
                        return None;
                    }
                }
                _ => return None,
            }
        }
        Some(_) => return None,
    }
    let mut snapshot: TempSnapshot = serde_json::from_value(value).ok()?;
    // Missing/nonfinite/negative power is unavailable, never a sentinel or cached old value.
    snapshot.cpu_temp = snapshot.cpu_temp.filter(|value| value.is_finite());
    snapshot.gpu_temp = snapshot.gpu_temp.filter(|value| value.is_finite());
    snapshot.mb_temp = snapshot.mb_temp.filter(|value| value.is_finite());
    snapshot.cpu_power = snapshot.cpu_power.filter(|value| value.is_finite() && *value >= 0.0);
    snapshot.igpu_power = snapshot.igpu_power.filter(|value| value.is_finite() && *value >= 0.0);
    Some(BridgeMessage::Sample(snapshot))
}

fn apply_bridge_message(state: &mut LhmState, message: BridgeMessage, now: Instant) {
    state.last_message = now;
    match message {
        BridgeMessage::Sample(snapshot) => {
            let has_value = snapshot.cpu_temp.is_some() || snapshot.gpu_temp.is_some()
                || snapshot.cpu_power.is_some() || snapshot.igpu_power.is_some();
            if has_value {
                state.last_update = now;
                state.driver_missing = false;
                state.last_bridge_error = None;
            }
            // All-null is communication, not sensor health; replace old values with null immediately.
            state.snapshot = Some(snapshot);
        }
        BridgeMessage::Initializing => state.snapshot = None,
        BridgeMessage::Retrying(error) => {
            if error == "PAWNIO_NOT_INSTALLED" { state.driver_missing = true; }
            state.snapshot = None;
            state.last_bridge_error = Some(error);
        }
    }
}

fn fresh_snapshot(state: &LhmState, now: Instant) -> Option<&TempSnapshot> {
    if state.driver_missing || state.h_process == 0
        || now.saturating_duration_since(state.last_update) > TELEMETRY_MAX_AGE
    {
        None
    } else {
        state.snapshot.as_ref()
    }
}

fn reset_bridge_stream(state: &mut LhmState, now: Instant) {
    state.last_message = now;
    state.snapshot = None;
    // Restart/probe is not evidence that the missing driver recovered.
    // Preserve last_update and the last bridge error until real consumer data arrives.
}

fn bridge_communication_expired(state: &LhmState, now: Instant) -> bool {
    now.saturating_duration_since(state.last_message) > BRIDGE_COMMUNICATION_TIMEOUT
}

/// LHM 桥接状态
struct LhmState {
    /// 子进程句柄（0 = 未启动/已退出；实际为 HANDLE）
    h_process: isize,
    /// bridge stdin 写端句柄（保持打开；关闭后 bridge 读到 EOF 自行退出）
    h_stdin_write: isize,
    /// 最近一次温度快照
    snapshot: Option<TempSnapshot>,
    /// 最近有效遥测时间，控制消息和全空快照绝不刷新。
    last_update: Instant,
    /// 最近已识别协议消息时间，与遥测新鲜度分离。
    last_message: Instant,
    /// 来自桥协议的可解释故障，不把 stderr 诊断当成遥测。
    last_bridge_error: Option<String>,
    /// PawnIO 驱动是否未安装（决定上层是否回退 WMI）
    driver_missing: bool,
    /// 缓存的 bridge 可执行文件路径（运行期自动重启用）
    bridge_path: Option<PathBuf>,
    /// 上次启动时刻（防重启风暴：bridge 崩溃循环时 2 秒内不重复拉起）
    last_start: Option<Instant>,
}

impl LhmState {
    fn new() -> Self {
        LhmState {
            h_process: 0,
            h_stdin_write: 0,
            snapshot: None,
            // 启动宽限由 last_message 控制；无 snapshot 时不会输出任何旧值。
            last_update: Instant::now(),
            last_message: Instant::now(),
            last_bridge_error: None,
            driver_missing: false,
            bridge_path: None,
            last_start: None,
        }
    }
}

static LHM_STATE: Lazy<Mutex<LhmState>> = Lazy::new(|| Mutex::new(LhmState::new()));

/// 找到 bridge 可执行文件路径（优先打包后的 resources，其次开发目录）
fn find_bridge_path(app: &tauri::AppHandle) -> Option<PathBuf> {
    // 打包后：resources 保留相对结构（lhm-bridge/bin/.../lhm-bridge.exe）或扁平放置
    if let Ok(resource_dir) = app.path().resource_dir() {
        let candidates = [
            resource_dir.join("lhm-bridge/bin/Release/net8.0/win-x64/publish/lhm-bridge.exe"),
            resource_dir.join("lhm-bridge.exe"),
        ];
        for path in candidates {
            if path.exists() {
                return Some(path);
            }
        }
    }

    // 开发时：项目内 publish 产物
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("lhm-bridge/bin/Release/net8.0/win-x64/publish/lhm-bridge.exe");
    if dev.exists() {
        return Some(dev);
    }

    None
}

/// 启动 bridge 子进程（应用启动时调用一次；此后由 ensure_alive 在运行期自动重启崩溃的 bridge）
pub fn ensure_bridge(app: &tauri::AppHandle) {
    // 锁内只做状态判断与记录；spawn 必须在锁外执行
    // （spawn_bridge 内部会再次加锁；Mutex 不可重入，持锁调用会死锁主线程）
    let start_path = {
        let mut state = LHM_STATE.lock().unwrap();

        // 已在运行：无需重启
        if state.h_process != 0 {
            return;
        }
        // 防重启风暴：bridge 启动后 2 秒内不重复拉起（崩溃循环保护）
        if state
            .last_start
            .map(|t| t.elapsed() < Duration::from_secs(5))
            .unwrap_or(false)
        {
            return;
        }

        let Some(path) = find_bridge_path(app) else {
            // bridge 未打包，标记不可用（上层回退 WMI）
            return;
        };
        state.bridge_path = Some(path.clone());
        state.last_start = Some(Instant::now());
        Some(path)
    };

    if let Some(path) = start_path {
        spawn_bridge(path);
    }
}

/// PawnIO 驱动是否未安装（供 UI 提示用）
pub fn is_driver_missing() -> bool {
    LHM_STATE.lock().unwrap().driver_missing
}

/// 运行期自愈：bridge 崩溃退出后，用缓存路径自动重启（由 get_realtime_stats 每秒调用）
pub fn ensure_alive() {
    let Ok(mut st) = LHM_STATE.lock() else { return };
    if st.h_process != 0 || st.bridge_path.is_none() {
        return;
    }
    // 防重启风暴：2 秒内不重复拉起
    if st
        .last_start
        .map(|t| t.elapsed() < Duration::from_secs(2))
        .unwrap_or(false)
    {
        return;
    }
    st.last_start = Some(Instant::now());
    let path = st.bridge_path.clone().unwrap();
    std::mem::drop(st);
    spawn_bridge(path);
}

/// 启动 bridge 子进程并启动解析线程（ensure_bridge / ensure_alive 共用）。
///
/// 安全说明：程序路径由「主程序自身目录/资源目录解析」得到并单独传参，
/// 命令行不含任何动态拼接的用户输入，不经 shell，无注入面。
fn spawn_bridge(path: PathBuf) {
    // stdin 管道：父进程持有写端保持打开（bridge 读 stdin，父进程退出关闭后 EOF 自退）
    unsafe {
        let mut stdout_r = HANDLE::default();
        let mut stdout_w = HANDLE::default();
        let mut stdin_r = HANDLE::default();
        let mut stdin_w = HANDLE::default();

        if CreatePipe(
            &mut stdout_r,
            &mut stdout_w,
            Some(&SECURITY_ATTRIBUTES {
                nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: std::ptr::null_mut(),
                bInheritHandle: true.into(),
            }),
            0,
        )
        .is_err()
        {
            return;
        }
        if CreatePipe(
            &mut stdin_r,
            &mut stdin_w,
            Some(&SECURITY_ATTRIBUTES {
                nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: std::ptr::null_mut(),
                bInheritHandle: true.into(),
            }),
            0,
        )
        .is_err()
        {
            let _ = CloseHandle(stdout_r);
            let _ = CloseHandle(stdout_w);
            return;
        }
        // 句柄继承精确控制：只让子进程继承它需要的端（stdin 读端 + stdout 写端）。
        // 否则子进程会继承 stdin 写端副本——父进程退出关闭句柄后，
        // 子进程仍持有写端副本，stdin EOF 永不到来，bridge 进程变成孤儿永不退出
        let _ = SetHandleInformation(stdout_r, HANDLE_FLAG_INHERIT.0, HANDLE_FLAGS(0));
        let _ = SetHandleInformation(stdout_w, HANDLE_FLAG_INHERIT.0, HANDLE_FLAG_INHERIT);
        let _ = SetHandleInformation(stdin_r, HANDLE_FLAG_INHERIT.0, HANDLE_FLAG_INHERIT);
        let _ = SetHandleInformation(stdin_w, HANDLE_FLAG_INHERIT.0, HANDLE_FLAGS(0));

        let exe_w: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        let cmd_const: &std::ffi::OsStr = std::ffi::OsStr::new("lhm-bridge");
        let mut cmd_w: Vec<u16> = cmd_const.encode_wide().chain(Some(0)).collect();

        let mut si = STARTUPINFOW::default();
        si.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
        si.dwFlags = STARTF_USESTDHANDLES;
        si.hStdInput = stdin_r;
        si.hStdOutput = stdout_w;
        si.hStdError = stdout_w;

        let mut pi = PROCESS_INFORMATION::default();
        if CreateProcessW(
            PCWSTR(exe_w.as_ptr()),
            Some(PWSTR(cmd_w.as_mut_ptr())),
            None,
            None,
            true,
            PROCESS_CREATION_FLAGS(CREATE_NO_WINDOW.0),
            None,
            PCWSTR::null(),
            &si,
            &mut pi,
        )
        .is_err()
        {
            let _ = CloseHandle(stdout_r);
            let _ = CloseHandle(stdout_w);
            let _ = CloseHandle(stdin_r);
            let _ = CloseHandle(stdin_w);
            return;
        }
        // 子进程持有继承副本；父进程关闭 stdout 写端（避免读端 EOF 永不到来），
        // 保留 stdin 写端打开以保活 bridge
        let _ = CloseHandle(stdout_w);
        let _ = CloseHandle(stdin_r);
        let _ = CloseHandle(pi.hThread);

        let file = std::fs::File::from_raw_handle(stdout_r.0 as *mut _);
        if let Ok(mut st) = LHM_STATE.lock() {
            st.h_process = pi.hProcess.0 as isize;
            st.h_stdin_write = stdin_w.0 as isize;
            // 清空旧快照：新 bridge 首帧到达前 OSD 显示 --，不残留重启前的旧值
            st.snapshot = None;
        }

        // 后台线程持续读取并解析 JSON Lines
        std::thread::spawn(move || {
            let reader = BufReader::new(file);
            for line in reader.lines() {
                let Ok(line) = line else { break };
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let Some(message) = parse_bridge_message(trimmed) else {
                    continue;
                };
                if let Ok(mut state) = LHM_STATE.lock() {
                    apply_bridge_message(&mut state, message, Instant::now());
                }
            }
            // stdout 关闭 = bridge 退出（由 ensure_alive 下次轮询时自动重启）
            if let Ok(mut state) = LHM_STATE.lock() {
                state.h_process = 0;
            }
        });
    }
}

/// 获取 CPU 温度（来自 LHM），数据超过 3 秒视为过期返回 None
pub fn get_cpu_temp() -> Option<f32> {
    let state = LHM_STATE.lock().unwrap();
    fresh_snapshot(&state, Instant::now())?.cpu_temp
}

/// 获取 GPU 温度（来自 LHM，NVML 不可用时的补充数据源）
pub fn get_gpu_temp() -> Option<f32> {
    let state = LHM_STATE.lock().unwrap();
    fresh_snapshot(&state, Instant::now())?.gpu_temp
}

/// 获取 CPU 封装功耗（W，来自 LHM Package Power 传感器）
pub fn get_cpu_power() -> Option<f32> {
    let state = LHM_STATE.lock().unwrap();
    fresh_snapshot(&state, Instant::now())?.cpu_power
}

/// 获取集显 Graphics 域功耗；只消费同名传感器，不借用独显或 CPU 总功耗。
pub fn get_igpu_power() -> Option<f32> {
    let state = LHM_STATE.lock().unwrap();
    fresh_snapshot(&state, Instant::now())?.igpu_power
}
