//! 固定版本 PresentMon 控制台的有界流式采集。只消费目标 PID 的显示事件，不安装服务或注入游戏。
//! 按实际输出识别 UTF-8/ASCII PIPE 与 UTF-16LE 文件重定向；不把文件编码套用到 PIPE。
//! 通过系统 QUERY 在发布前检查 ETW 缓冲区丢失；主链/显示面归因及缺测独立于 FG 配置。
//! 会话级 EventsLost 可能来自非目标进程，不能一刀切作废目标；目标显示数据由逐行解析、
//! 新鲜度与显示时间一致性校验兜底，PresentMon 自己报告 present 溢出或缓冲区丢失仍会作废。
use super::presentmon_data::{CsvHeader, DisplayTracker};
use once_cell::sync::Lazy;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc, Arc, Condvar, Mutex,
};
use std::time::{Duration, Instant};
use tauri::Manager;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Diagnostics::Etw::{
    ControlTraceW, CONTROLTRACE_HANDLE, EVENT_TRACE_CONTROL, EVENT_TRACE_PROPERTIES,
};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
    SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};
use windows::Win32::System::Threading::{WaitForSingleObject, CREATE_NO_WINDOW};

const TOOL_NAME: &str = "PresentMon-2.6.0-x64.exe";
const TOOL_SHA256: &str = "b2a706bc6ad475749e3b7e3409263aa1e6906d45bdcf993f6dbc0f660188f1af";
const MAX_LINE_UNITS: usize = 32768;
/// 会话尚未出现在 WMI 中：刚启动时的瞬态，与真的丢包必须分开处理。
const ERROR_WMI_INSTANCE_NOT_FOUND: u32 = 4201;
/// 表头到达后给会话对象两秒的出现窗口，超过才认定本次采集没建立。
const SESSION_GRACE_TICKS: u32 = 8;
/// 清理未确认后每隔多久重试一次停止，避免一次失败永久停采。
const CLEANUP_RETRY_INTERVAL: Duration = Duration::from_secs(30);
/// 一次采集至少活这么久才算健康，用来清零重启退避。
const HEALTHY_RUN: Duration = Duration::from_secs(30);
/// 连续多少次「15 秒无输出」后停用 PresentMon（切回该目标时再试）。
const NO_OUTPUT_ATTEMPTS: u32 = 3;
static WORKER_STARTED: AtomicBool = AtomicBool::new(false);
static SHARED: Lazy<Arc<(Mutex<State>, Condvar)>> =
    Lazy::new(|| Arc::new((Mutex::new(State::default()), Condvar::new())));

#[derive(Default)]
struct State {
    path: Option<PathBuf>,
    target: Option<u32>,
    epoch: u64,
    shutdown: bool,
    worker_finished: bool,
    health_failed: bool,
    cleanup_blocked: bool,
    cleanup_retry_at: Option<Instant>,
    restart_attempts: u32,
    no_output_attempts: u32,
    exhausted: bool,
    session: Option<String>,
    tracker: Option<DisplayTracker>,
    status: &'static str,
    error: Option<String>,
}

/// PresentMon 会话查询结果；未创建、已丢失与查询失败不能混为一谈。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TraceStatus {
    Healthy,
    Lost,
    Pending,
    Unavailable,
}

/// 4201 只说明会话对象还没出现，按丢失处理会把每次正常启动都判死。
fn classify_trace_query(result: Result<bool, u32>) -> TraceStatus {
    match result {
        Ok(false) => TraceStatus::Healthy,
        Ok(true) => TraceStatus::Lost,
        Err(ERROR_WMI_INSTANCE_NOT_FOUND) => TraceStatus::Pending,
        Err(_) => TraceStatus::Unavailable,
    }
}

/// 失败后按指数退避重启，封顶十五秒，避免坏目标把重启打成忙循环。
fn restart_delay(failed_attempts: u32) -> Duration {
    match failed_attempts {
        0 => Duration::from_secs(1),
        1 => Duration::from_secs(2),
        2 => Duration::from_secs(4),
        3 => Duration::from_secs(8),
        _ => Duration::from_secs(15),
    }
}

impl State {
    /// 不确定的清理不能由新目标或重试计时绕过。
    fn ready(&self) -> bool {
        !self.shutdown
            && !self.cleanup_blocked
            && !self.exhausted
            && self.path.is_some()
            && self.target.is_some()
    }
}

/// 记录一次采集结束并安排下一次重试；连续无输出达到阈值后停用。
///
/// 参数：`state` 为当前控制器状态，`result` 为本次采集退出结果，
/// `ran_for` 为本次采集存活时间。返回后：普通失败增加重启退避；
/// 连续 3 次「十五秒无输出」将 `exhausted` 置真并保持 `unavailable`，
/// 不再周期性启动子进程和 ETW 会话；健康运行满 30 秒则清零退避计数。
fn settle_capture_backoff(state: &mut State, result: &Result<(), String>, ran_for: Duration) {
    state.tracker = None;
    let error_text = result.as_ref().err().map(String::as_str);
    if error_text.is_some_and(|error| error.contains("十五秒无输出")) {
        state.no_output_attempts = state.no_output_attempts.saturating_add(1);
    } else if result.is_ok() && ran_for >= HEALTHY_RUN {
        state.no_output_attempts = 0;
        state.restart_attempts = 0;
        state.exhausted = false;
        state.error = None;
        state.status = if state.path.is_some() && state.target.is_some() {
            "starting"
        } else {
            "unavailable"
        };
        return;
    }
    if state.no_output_attempts >= NO_OUTPUT_ATTEMPTS {
        state.exhausted = true;
        state.status = "unavailable";
        state.error = Some(
            "PresentMon 连续 3 次未产生帧数据（可能不兼容当前 Windows 版本），已停用并回退到 PID Present；切换目标后重试"
                .into(),
        );
    } else {
        state.restart_attempts = state.restart_attempts.saturating_add(1);
        state.status = if state.restart_attempts > 1 {
            "restarting"
        } else {
            "error"
        };
        state.error = Some(
            error_text
                .unwrap_or("采集进程已退出，等待重试")
                .to_string(),
        );
    }
}

/// 可复核的生产/诊断快照；来源只在统计有效时返回，不把 surface 称为主交换链。
#[derive(Debug, Clone, Serialize)]
pub struct Snapshot {
    pub pid: Option<u32>,
    pub swap_chain: Option<String>,
    pub surface: Option<String>,
    pub fps: Option<f64>,
    pub fps_1pct: Option<f64>,
    pub fps_01pct: Option<f64>,
    pub frame_time: Option<f64>,
    pub generated_type: Option<&'static str>,
    pub source: Option<&'static str>,
    pub status: &'static str,
    pub error: Option<String>,
}

/// 使用实际 QPC 域做时效检查，与 CSV TimeInQPC 保持一致。
fn clock() -> (u64, u64) {
    unsafe {
        let mut frequency = 0;
        let mut now = 0;
        if windows::Win32::System::Performance::QueryPerformanceFrequency(&mut frequency).is_err()
            || windows::Win32::System::Performance::QueryPerformanceCounter(&mut now).is_err()
            || frequency <= 0
            || now <= 0
        {
            return (0, 0);
        }
        (frequency as u64, now as u64)
    }
}

/// 校验时持有只允许读取的 Windows 文件句柄，阻止校验后到启动期间替换映像。
fn lock_verified_tool(path: &Path) -> Result<std::fs::File, String> {
    let mut file = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(path)
        .map_err(|_| "PresentMon 资源缺失、不可读或被占用".to_string())?;
    let metadata = file
        .metadata()
        .map_err(|_| "PresentMon 资源不可读".to_string())?;
    if !metadata.is_file() || metadata.len() != 980_320 {
        return Err("PresentMon 资源大小不匹配".into());
    }
    let mut bytes = Vec::with_capacity(980_320);
    file.read_to_end(&mut bytes)
        .map_err(|_| "PresentMon 资源不可读".to_string())?;
    if format!("{:x}", Sha256::digest(&bytes)) != TOOL_SHA256 {
        return Err("PresentMon SHA-256 不匹配".into());
    }
    Ok(file)
}

/// 初始化检查和每次启动检查使用同一固定映像校验。
fn verify_tool(path: &Path) -> Result<(), String> {
    lock_verified_tool(path).map(|_| ())
}

/// 配置采集资源但不立即抓所有进程；需要目标时由后台控制器启动。
pub fn configure_with_path(path: &Path) -> Result<(), String> {
    {
        let state = SHARED.0.lock().unwrap();
        if state.shutdown || state.cleanup_blocked {
            return Err("采集器已关闭或清理未确认，拒绝重新配置".into());
        }
    }
    if let Err(error) = verify_tool(path) {
        let mut state = SHARED.0.lock().unwrap();
        state.path = None;
        state.status = "unavailable";
        state.error = Some(error.clone());
        state.epoch += 1;
        state.tracker = None;
        SHARED.1.notify_all();
        return Err(error);
    }
    {
        let mut state = SHARED.0.lock().unwrap();
        state.path = Some(path.to_path_buf());
        state.status = "idle";
        state.error = None;
    }
    if !WORKER_STARTED.swap(true, Ordering::SeqCst) {
        let shared = Arc::clone(&SHARED);
        if std::thread::Builder::new()
            .name("nanostat-presentmon".into())
            .spawn(move || worker(shared))
            .is_err()
        {
            WORKER_STARTED.store(false, Ordering::SeqCst);
            return Err("无法启动 PresentMon 控制线程".into());
        }
    }
    SHARED.1.notify_all();
    Ok(())
}

/// 先找安装资源，再找开发资产；不搜索任意 PATH 可执行文件。
pub fn configure(app: &tauri::AppHandle) {
    let mut candidates = Vec::new();
    if let Ok(dir) = app.path().resource_dir() {
        candidates.push(dir.join("tools").join(TOOL_NAME));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("tools").join(TOOL_NAME));
        }
    }
    candidates.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tools")
            .join(TOOL_NAME),
    );
    let result = candidates
        .iter()
        .find(|path| path.is_file())
        .map(|path| configure_with_path(path));
    if result.is_none() {
        let _ = configure_with_path(Path::new("presentmon-resource-missing"));
    }
}

/// 更换目标时立即作废旧统计，后台控制器只停止自己创建的唯一命名会话。
pub fn set_target_pid(pid: Option<u32>) {
    let pid = pid.filter(|pid| *pid != 0);
    let mut state = SHARED.0.lock().unwrap();
    if state.target == pid {
        return;
    }
    state.target = pid;
    state.epoch += 1;
    state.restart_attempts = 0;
    state.no_output_attempts = 0;
    state.exhausted = false;
    state.tracker = None;
    if !state.cleanup_blocked {
        state.session = None;
        state.health_failed = false;
    }
    if state.path.is_some() && !state.cleanup_blocked {
        state.status = if pid.is_some() { "starting" } else { "idle" };
        state.error = None;
    }
    SHARED.1.notify_all();
}

/// 读取同一锁下的目标、统计与状态；空值或过期时不续报缓存。
pub fn snapshot() -> Snapshot {
    let mut state = SHARED.0.lock().unwrap();
    let mut result = Snapshot {
        pid: state.target,
        swap_chain: None,
        surface: None,
        fps: None,
        fps_1pct: None,
        fps_01pct: None,
        frame_time: None,
        generated_type: None,
        source: None,
        status: if state.status.is_empty() {
            "unavailable"
        } else {
            state.status
        },
        error: state.error.clone(),
    };
    if state.status != "running" || state.health_failed {
        return result;
    }
    let session_status = state
        .session
        .as_deref()
        .map_or(TraceStatus::Pending, |name| classify_trace_query(trace_loss(name)));
    if session_status != TraceStatus::Healthy {
        state.health_failed = true;
        state.tracker = None;
        state.status = "error";
        state.error = Some(
            match session_status {
                TraceStatus::Lost => "ETW 缓冲区丢失，显示统计已作废",
                TraceStatus::Pending => "PresentMon 会话已消失，等待重启",
                _ => "ETW 健康查询失败，显示统计已作废",
            }
            .into(),
        );
        result.status = "error";
        result.error = state.error.clone();
        return result;
    }
    if let Some(tracker) = state.tracker.as_mut() {
        let data = tracker.snapshot(clock().1);
        result.fps = data.metrics.fps;
        result.fps_1pct = data.metrics.fps_1pct;
        result.fps_01pct = data.metrics.fps_01pct;
        result.frame_time = data.metrics.frame_time_ms;
        result.generated_type = data.generated_type;
        result.swap_chain = data.swap_chain.map(|address| format!("0x{address:X}"));
        result.surface = data
            .display_surface
            .map(|(source, layer)| format!("{source}:{layer}"));
        if data.ambiguous {
            result.status = "ambiguous";
        } else if result.fps.is_some() {
            result.source = Some(if data.display_surface.is_some() {
                "presentmon-surface"
            } else {
                "presentmon-swapchain"
            });
        } else {
            result.status = "waiting";
        }
    }
    result
}

/// 应用正常退出时发停止信号；所有输出线程使用代际检查，不能回写新目标。
pub fn shutdown() {
    let mut state = SHARED.0.lock().unwrap();
    state.shutdown = true;
    state.epoch += 1;
    state.tracker = None;
    SHARED.1.notify_all();
    let (state, _) = SHARED
        .1
        .wait_timeout_while(state, Duration::from_secs(5), |s| {
            WORKER_STARTED.load(Ordering::SeqCst) && !s.worker_finished
        })
        .unwrap();
    if WORKER_STARTED.load(Ordering::SeqCst) && !state.worker_finished {
        eprintln!("PresentMon 控制器退出未在五秒内确认；不能称为清理成功");
    }
}

/// 等待下一个采集任务；清理未确认时周期性重试解除阻塞，而不是永久停采。
/// 返回 None 表示已收到关闭请求。
fn next_job(shared: &Arc<(Mutex<State>, Condvar)>) -> Option<(PathBuf, u32, u64)> {
    loop {
        let mut state = shared.0.lock().unwrap();
        if state.shutdown {
            state.worker_finished = true;
            shared.1.notify_all();
            return None;
        }
        if state.cleanup_blocked {
            let now = Instant::now();
            let due = state.cleanup_retry_at.is_none_or(|at| now >= at);
            if due {
                let session = state.session.clone();
                drop(state);
                let result = match session.as_deref() {
                    Some(name) => stop_owned_session(name),
                    None => Ok(false),
                };
                let mut state = shared.0.lock().unwrap();
                match result {
                    Ok(_) => {
                        state.cleanup_blocked = false;
                        state.cleanup_retry_at = None;
                        state.session = None;
                        if state.path.is_some() && state.target.is_some() {
                            state.status = "starting";
                        }
                        state.error = None;
                        shared.1.notify_all();
                    }
                    Err(error) => {
                        state.cleanup_retry_at = Some(now + CLEANUP_RETRY_INTERVAL);
                        state.error = Some(error);
                    }
                }
                continue;
            }
            let wait = state
                .cleanup_retry_at
                .map_or(Duration::from_secs(5), |at| {
                    at.saturating_duration_since(Instant::now())
                        .min(Duration::from_secs(5))
                })
                .max(Duration::from_millis(50));
            let _ = shared.1.wait_timeout(state, wait).unwrap();
            continue;
        }
        if state.ready() {
            let pid = state.target.unwrap();
            let frequency = clock().0;
            state.health_failed = false;
            state.session = None;
            state.tracker = Some(DisplayTracker::new(pid, frequency));
            state.status = "starting";
            state.error = None;
            return Some((state.path.clone().unwrap(), pid, state.epoch));
        }
        drop(shared.1.wait(state).unwrap());
    }
}

/// 控制工作线程：进程创建、停止与等待都在共享锁之外；失败按退避重启。
fn worker(shared: Arc<(Mutex<State>, Condvar)>) {
    loop {
        let attempt_started = Instant::now();
        let Some((path, pid, epoch)) = next_job(&shared) else {
            return;
        };
        let session = format!("NanoStatPM-{}-{epoch}-{}", std::process::id(), clock().1);
        let capture_result = capture(&shared, &path, pid, epoch, &session);
        let mut state = shared.0.lock().unwrap();
        if capture_result
            .as_ref()
            .err()
            .is_some_and(|error| error.contains("未确认"))
        {
            // 清理不确定时保留唯一会话所有权，禁止换名重试，避免累积残留。
            state.cleanup_blocked = true;
            state.cleanup_retry_at = Some(Instant::now() + CLEANUP_RETRY_INTERVAL);
            state.session = Some(session);
            state.tracker = None;
            state.status = "cleanup_error";
            state.error = capture_result.err();
            continue;
        }
        if state.epoch == epoch {
            settle_capture_backoff(&mut state, &capture_result, attempt_started.elapsed());
            if state.exhausted {
                // 停用后回到 next_job 的 condvar 等待，目标变化会重置并唤醒。
                continue;
            }
            // 有新目标立即醒来；同一个失败目标按退避重启。
            let delay = restart_delay(state.restart_attempts.saturating_sub(1));
            let _ = shared
                .1
                .wait_timeout_while(state, delay, |s| !s.shutdown && s.epoch == epoch)
                .unwrap();
        }
    }
}

struct Job(HANDLE);
impl Drop for Job {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// 子进程绑定 KILL_ON_JOB_CLOSE，主进程崩溃时不留下持续采集的孤儿进程。
fn attach_job(child: &Child) -> Result<Job, String> {
    unsafe {
        let handle = CreateJobObjectW(None, PCWSTR::null())
            .map_err(|_| "无法创建采集进程 Job".to_string())?;
        let job = Job(handle);
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        SetInformationJobObject(
            handle,
            JobObjectExtendedLimitInformation,
            &limits as *const _ as *const _,
            std::mem::size_of_val(&limits) as u32,
        )
        .map_err(|_| "无法设置采集进程 Job".to_string())?;
        AssignProcessToJobObject(handle, HANDLE(child.as_raw_handle()))
            .map_err(|_| "无法绑定采集子进程 Job".to_string())?;
        Ok(job)
    }
}

/// 使用对齐的缓冲查询或停止精确自建会话；查询失败绝不等同于零丢失。
/// 只把缓冲区丢失视为致命缺口：会话级 ETW EventsLost 无法归因到目标进程，
/// Longshot（Vulkan GPU GDI）实测每秒稳定丢几条例行事件，但目标显示行 715/715
/// 完整且帧率 90.045 与游戏自报 90.0 一致；目标数据质量由解析与显示追踪器自行校验。
fn control_trace(name: &str, control: u32) -> Result<bool, u32> {
    unsafe {
        let wide: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
        let size = std::mem::size_of::<EVENT_TRACE_PROPERTIES>() + wide.len() * 2;
        let mut buffer =
            vec![0usize; (size + std::mem::size_of::<usize>() - 1) / std::mem::size_of::<usize>()];
        let properties = buffer.as_mut_ptr() as *mut EVENT_TRACE_PROPERTIES;
        (*properties).Wnode.BufferSize = (buffer.len() * std::mem::size_of::<usize>()) as u32;
        (*properties).LoggerNameOffset = std::mem::size_of::<EVENT_TRACE_PROPERTIES>() as u32;
        let result = ControlTraceW(
            CONTROLTRACE_HANDLE::default(),
            PCWSTR(wide.as_ptr()),
            properties,
            EVENT_TRACE_CONTROL(control),
        );
        if result.0 != 0 {
            return Err(result.0);
        }
        Ok((*properties).RealTimeBuffersLost != 0 || (*properties).LogBuffersLost != 0)
    }
}

/// 发布前读取系统累计丢失计数，不能依赖控制台退出后的警告。
fn trace_loss(name: &str) -> Result<bool, u32> {
    control_trace(name, 0)
}

/// 仅停止本控制器生成的唯一名称，并核对已不存在；不接管其他工具会话。
fn stop_owned_session(name: &str) -> Result<bool, String> {
    let before = trace_loss(name);
    let stopped = control_trace(name, 1);
    if matches!(trace_loss(name), Err(4201)) {
        return Ok(matches!(before, Ok(true)) || matches!(stopped, Ok(true)));
    }
    Err("PresentMon 自建 ETW 会话未确认停止".into())
}

/// 启动失败时有限等待和清理自己的 Child；不做无界 wait。
fn finish_child(child: &mut Child, session: &str) -> Result<(), String> {
    let _ = stop_owned_session(session);
    unsafe {
        let _ = WaitForSingleObject(HANDLE(child.as_raw_handle()), 3000);
    }
    if !matches!(child.try_wait(), Ok(Some(_))) {
        let _ = child.kill();
    }
    unsafe {
        let _ = WaitForSingleObject(HANDLE(child.as_raw_handle()), 2000);
    }
    let exited = matches!(child.try_wait(), Ok(Some(_)));
    // 初始化期间第一次 STOP 可能早于会话创建；退出确认后必须再次定向清理。
    stop_owned_session(session)?;
    if !exited {
        return Err("启动失败的采集进程退出未确认".into());
    }
    Ok(())
}

enum Message {
    Line(bool, String),
    End(bool),
    Error(String),
}

/// 一个 PID 一个采集器；stdout/stderr 都读取，避免被未消费的错误管道卡住。
fn capture(
    shared: &Arc<(Mutex<State>, Condvar)>,
    path: &Path,
    pid: u32,
    epoch: u64,
    session: &str,
) -> Result<(), String> {
    // 复核并锁住每次实际执行的映像，不信任几分钟前的初始化校验。
    let _verified_image = lock_verified_tool(path)?;
    let mut child = Command::new(path)
        .args([
            "--process_id",
            &pid.to_string(),
            "--session_name",
            session,
            "--output_stdout",
            "--qpc_time",
            "--track_frame_type",
            "--track_app_timing",
            "--write_display_metadata",
            "--write_display_time",
            "--write_frame_id",
            "--no_track_gpu",
            "--no_track_input",
            "--terminate_on_proc_exit",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW.0)
        .spawn()
        .map_err(|_| "PresentMon 子进程启动失败".to_string())?;
    let job = match attach_job(&child) {
        Ok(job) => job,
        Err(error) => {
            finish_child(&mut child, session)?;
            return Err(error);
        }
    };
    {
        let mut state = shared.0.lock().unwrap();
        if state.epoch == epoch {
            state.session = Some(session.to_string());
        }
    }
    let (tx, rx) = mpsc::sync_channel(128);
    let stdout = spawn_reader(child.stdout.take().unwrap(), tx.clone(), false);
    let stderr = spawn_reader(child.stderr.take().unwrap(), tx, true);
    let (frequency, _) = clock();
    let mut header = None;
    let mut last_output = Instant::now();
    let mut last_health = Instant::now();
    let mut session_missing = 0u32;
    let mut stdout_ended = false;
    let mut stderr_ended = false;
    let mut outcome = loop {
        {
            let state = shared.0.lock().unwrap();
            if state.shutdown || state.epoch != epoch {
                break Ok(());
            }
            if state.health_failed {
                break Err("ETW 健康门控失效，显示统计已作废".into());
            }
        }
        if header.is_some() && last_health.elapsed() >= Duration::from_millis(250) {
            last_health = Instant::now();
            match classify_trace_query(trace_loss(session)) {
                TraceStatus::Healthy => session_missing = 0,
                TraceStatus::Lost => break Err("ETW 缓冲区丢失，显示统计已作废".into()),
                TraceStatus::Pending => {
                    // 表头已到但会话对象迟迟不出现：宽限两秒再判本次采集没建立。
                    session_missing += 1;
                    if session_missing > SESSION_GRACE_TICKS {
                        break Err("PresentMon 会话未建立，等待重启".into());
                    }
                }
                TraceStatus::Unavailable => {
                    break Err("ETW 健康查询失败，显示统计已作废".into())
                }
            }
        }
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(Message::Line(true, line)) => {
                // 会话级 EventsLost 可能来自非目标进程，由显示追踪器逐行兜底；
                // PresentMon 自己报告 present 溢出或缓冲区丢失才是目标数据缺口。
                if line.contains("ETW buffers were lost")
                    || line.contains("overflowed present events")
                {
                    break Err("PresentMon 报告 ETW 缓冲区丢失或 present 溢出，显示统计已作废".into());
                }
                if line.to_ascii_lowercase().contains("error:") {
                    break Err("PresentMon 报告采集错误".into());
                }
            }
            Ok(Message::Line(false, line)) => {
                if line.trim().is_empty() {
                    continue;
                }
                last_output = Instant::now();
                if header.is_none() {
                    header = CsvHeader::parse(&line);
                    if header.is_none() {
                        break Err("PresentMon CSV 协议不匹配".into());
                    }
                    continue;
                }
                let mut state = shared.0.lock().unwrap();
                if state.epoch != epoch {
                    continue;
                }
                if let Some(sample) = header.as_ref().unwrap().parse_row(&line, frequency) {
                    if let Some(tracker) = state.tracker.as_mut() {
                        tracker.ingest(sample, clock().1);
                    }
                }
                state.status = "running";
            }
            Ok(Message::End(false)) => {
                stdout_ended = true;
                break Ok(());
            }
            Ok(Message::End(true)) => {
                stderr_ended = true;
            }
            Ok(Message::Error(error)) => break Err(error),
            Err(mpsc::RecvTimeoutError::Disconnected) => break Ok(()),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if matches!(child.try_wait(), Ok(Some(_))) {
                    break Ok(());
                }
                if last_output.elapsed() > Duration::from_secs(15) {
                    break Err("PresentMon 十五秒无输出，等待重启".into());
                }
            }
        }
    };
    // 任何退出/错误先作废当前代际，绝不在清理的数秒间继续发布历史。
    {
        let mut state = shared.0.lock().unwrap();
        if state.epoch == epoch {
            state.tracker = None;
            state.health_failed = true;
            state.status = "stopping";
            state.error = outcome.as_ref().err().cloned();
        }
    }
    match stop_owned_session(session) {
        Ok(true) => outcome = Err("停止时发现 ETW 数据丢失".into()),
        Err(error) => outcome = Err(error),
        _ => {}
    }
    // 正常停止期间仍排空 stdout/stderr，但不再发布。队列满不能阻止 collector 退出。
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut exited = false;
    while Instant::now() < deadline {
        exited = matches!(child.try_wait(), Ok(Some(_)));
        if exited && stdout_ended && stderr_ended {
            break;
        }
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(Message::End(false)) => stdout_ended = true,
            Ok(Message::End(true)) => stderr_ended = true,
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                stdout_ended = true;
                stderr_ended = true;
            }
            Ok(Message::Line(true, line))
                if line.contains("ETW buffers were lost")
                    || line.contains("overflowed present events") =>
            {
                outcome = Err("停止时发现 ETW 缓冲区丢失或 present 溢出".into())
            }
            _ => {}
        }
    }
    if !exited {
        let _ = child.kill();
    }
    drop(job);
    unsafe {
        let _ = WaitForSingleObject(HANDLE(child.as_raw_handle()), 2000);
    }
    exited = matches!(child.try_wait(), Ok(Some(_)));
    drop(rx); // 解除可能阻塞的 reader.send
    if exited {
        let _ = stdout.join();
        let _ = stderr.join();
    } else {
        outcome = Err("采集进程退出未确认，停止发布".into());
    }
    if let Err(error) = stop_owned_session(session) {
        outcome = Err(error);
    }
    outcome
}

/// 解码字节块的边界不等于字符/CSV 行边界；限制单行大小，不累计完整采集文件。
#[derive(Default)]
struct Utf16Lines {
    odd: Option<u8>,
    started: bool,
    line: Vec<u16>,
}
impl Utf16Lines {
    /// 流式处理带 BOM 的 UTF-16LE，每行严格验证代理对。
    fn feed(&mut self, bytes: &[u8]) -> Result<Vec<String>, String> {
        let mut lines = Vec::new();
        for &byte in bytes {
            let Some(first) = self.odd.take() else {
                self.odd = Some(byte);
                continue;
            };
            let unit = u16::from_le_bytes([first, byte]);
            if !self.started {
                self.started = true;
                if unit != 0xfeff {
                    return Err("PresentMon 输出不是预期 UTF-16LE BOM".into());
                }
                continue;
            }
            if unit == 10 {
                if self.line.last() == Some(&13) {
                    self.line.pop();
                }
                lines.push(
                    String::from_utf16(&self.line)
                        .map_err(|_| "PresentMon 输出无效 UTF-16".to_string())?,
                );
                self.line.clear();
            } else {
                if self.line.len() == MAX_LINE_UNITS {
                    return Err("PresentMon CSV 行超过上限".into());
                }
                self.line.push(unit);
            }
        }
        Ok(lines)
    }
    /// EOF 的截断字符不是完整行，不能伪装成成功采样。
    fn finish(&mut self) -> Result<Option<String>, String> {
        if self.odd.is_some() {
            return Err("PresentMon 输出截断 UTF-16 字符".into());
        }
        if self.line.is_empty() {
            return Ok(None);
        }
        Err("PresentMon 输出截断 CSV 行".into())
    }
}

/// 磁盘重定向与 PIPE 的 CRT 编码不同；按 BOM/字节特征区分，数字协议不猜编码。
#[derive(Default)]
struct OutputLines {
    prefix: Vec<u8>,
    mode: Option<bool>, // true=UTF-16LE，false=UTF-8/ASCII PIPE
    utf16: Utf16Lines,
    utf8: Vec<u8>,
}
impl OutputLines {
    /// 保存不完整 BOM、字符与行；UTF-8 只在完整换行后解码。
    fn feed(&mut self, bytes: &[u8]) -> Result<Vec<String>, String> {
        if self.mode.is_none() {
            self.prefix.extend_from_slice(bytes);
            if self.prefix.len() < 2 {
                return Ok(Vec::new());
            }
            if self.prefix.starts_with(&[255, 254]) {
                self.mode = Some(true);
            } else if self.prefix[1] == 0 {
                self.mode = Some(true);
                self.utf16.started = true;
            } else {
                if self.prefix.starts_with(&[239, 187]) && self.prefix.len() < 3 {
                    return Ok(Vec::new());
                }
                self.mode = Some(false);
                if self.prefix.starts_with(&[239, 187, 191]) {
                    self.prefix.drain(..3);
                }
            }
            let pending = std::mem::take(&mut self.prefix);
            return self.feed(&pending);
        }
        if self.mode == Some(true) {
            return self.utf16.feed(bytes);
        }
        let mut lines = Vec::new();
        for &byte in bytes {
            if byte == 10 {
                if self.utf8.last() == Some(&13) {
                    self.utf8.pop();
                }
                let line = String::from_utf8(std::mem::take(&mut self.utf8))
                    .map_err(|_| "PIPE 输出不是有效 UTF-8/ASCII".to_string())?;
                lines.push(line);
            } else {
                if byte == 0 || self.utf8.len() >= MAX_LINE_UNITS * 2 {
                    return Err("PIPE 输出损坏或行过长".into());
                }
                self.utf8.push(byte);
            }
        }
        Ok(lines)
    }
    /// EOF 的未换行尾部不得作为完整 CSV 数据行。
    fn finish(&mut self) -> Result<Option<String>, String> {
        if self.mode == Some(true) {
            return self.utf16.finish();
        }
        if !self.prefix.is_empty() || !self.utf8.is_empty() {
            return Err("PIPE 输出截断 CSV 行".into());
        }
        Ok(None)
    }
}

/// 把两种管道转成有限队列；接收端取消后直接停止并释放读端。
fn spawn_reader<R: Read + Send + 'static>(
    mut reader: R,
    tx: mpsc::SyncSender<Message>,
    stderr: bool,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut decoder = OutputLines::default();
        let mut buffer = [0u8; 8192];
        loop {
            match reader.read(&mut buffer) {
                Ok(0) => {
                    match decoder.finish() {
                        Ok(Some(line)) => {
                            let _ = tx.send(Message::Line(stderr, line));
                        }
                        Err(error) => {
                            let _ = tx.send(Message::Error(error));
                        }
                        _ => {}
                    }
                    let _ = tx.send(Message::End(stderr));
                    return;
                }
                Ok(size) => match decoder.feed(&buffer[..size]) {
                    Ok(lines) => {
                        for line in lines {
                            if tx.send(Message::Line(stderr, line)).is_err() {
                                return;
                            }
                        }
                    }
                    Err(error) => {
                        let _ = tx.send(Message::Error(error));
                        return;
                    }
                },
                Err(_) => {
                    let _ = tx.send(Message::Error("PresentMon 管道读取失败".into()));
                    return;
                }
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    /// 固定采集映像校验后仍持有共享读取锁，不能在执行前被写入或删除。
    #[test]
    fn verified_image_remains_locked_until_execution() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tools")
            .join(TOOL_NAME);
        let image = lock_verified_tool(&path).expect("固定官方采集资源必须可校验");
        assert!(std::fs::OpenOptions::new().write(true).open(&path).is_err());
        drop(image);
    }

    /// UTF-16 字节逐个到达、代理对和 CRLF 都不能破坏 CSV 行。
    #[test]
    fn utf16_chunk_boundaries_are_not_lines() {
        let source = "\u{feff}Application,ProcessID\r\n绝区零😀,42\r\n";
        let mut decoder = Utf16Lines::default();
        let bytes: Vec<u8> = source.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let mut lines = Vec::new();
        for byte in bytes {
            lines.extend(decoder.feed(&[byte]).unwrap());
        }
        assert_eq!(lines, ["Application,ProcessID", "绝区零😀,42"]);
        assert!(decoder.finish().unwrap().is_none());
    }
    /// 清理不确定时，即使更换目标也不启动新的会话。
    #[test]
    fn unconfirmed_cleanup_is_fail_closed() {
        let mut state = State {
            path: Some(PathBuf::from("verified-tool")),
            target: Some(42),
            ..Default::default()
        };
        assert!(state.ready());
        state.cleanup_blocked = true;
        state.session = Some("owned-session".into());
        assert!(!state.ready());
        state.target = Some(43);
        state.epoch += 1;
        assert!(!state.ready());
        assert_eq!(state.session.as_deref(), Some("owned-session"));
        state.shutdown = true;
        assert!(!state.ready());
    }

    /// PIPE 无 BOM 与磁盘 UTF-16LE BOM 均可逐字节解码，不接受 EOF 残缺行。
    #[test]
    fn pipe_and_disk_encodings_preserve_protocol_lines() {
        for source in [
            b"Application,ProcessID\r\nX,42\r\n".to_vec(),
            "\u{feff}Application,ProcessID\r\nX,42\r\n"
                .encode_utf16()
                .flat_map(u16::to_le_bytes)
                .collect(),
        ] {
            let mut decoder = OutputLines::default();
            let mut lines = Vec::new();
            for byte in source {
                lines.extend(decoder.feed(&[byte]).unwrap());
            }
            assert_eq!(lines, ["Application,ProcessID", "X,42"]);
            assert!(decoder.finish().unwrap().is_none());
        }
        let mut partial = OutputLines::default();
        partial.feed(b"X,42,12").unwrap();
        assert!(partial.finish().is_err());
    }

    /// 不同编码、截断与过长输入不能默默进入统计。
    #[test]
    fn malformed_or_unbounded_utf16_is_rejected() {
        assert!(Utf16Lines::default().feed(b"Application").is_err());
        let mut odd = Utf16Lines::default();
        odd.feed(&[255, 254, 1]).unwrap();
        assert!(odd.finish().is_err());
        let mut long = Utf16Lines::default();
        let bytes: Vec<u8> = std::iter::once(0xfeffu16)
            .chain(std::iter::repeat_n(65, MAX_LINE_UNITS + 1))
            .flat_map(u16::to_le_bytes)
            .collect();
        assert!(long.feed(&bytes).is_err());
    }

    /// 会话尚未建立不能等同丢包，否则每次正常启动都会被判死。
    #[test]
    fn session_pending_is_not_treated_as_loss() {
        assert_eq!(classify_trace_query(Ok(false)), TraceStatus::Healthy);
        assert_eq!(classify_trace_query(Ok(true)), TraceStatus::Lost);
        assert_eq!(
            classify_trace_query(Err(ERROR_WMI_INSTANCE_NOT_FOUND)),
            TraceStatus::Pending
        );
        assert_eq!(classify_trace_query(Err(5)), TraceStatus::Unavailable);
    }

    /// 重启退避递增并封顶，不能退化成固定等待或忙循环。
    #[test]
    fn restart_backoff_grows_then_caps() {
        let delays: Vec<u64> = (0..6).map(|n| restart_delay(n).as_secs()).collect();
        assert_eq!(delays, [1, 2, 4, 8, 15, 15]);
    }

    /// 连续 3 次 15 秒无输出说明 PresentMon 与当前系统不兼容：停止重启，
    /// 不再每 15 秒创建子进程和 ETW 会话；健康运行则清零退避计数。
    #[test]
    fn repeated_no_output_exhausts_retries_and_healthy_run_resets() {
        let mut state = State {
            path: Some(PathBuf::from("verified-tool")),
            target: Some(42),
            ..Default::default()
        };
        let no_output: Result<(), String> = Err("PresentMon 十五秒无输出，等待重启".into());
        for attempt in 1..=NO_OUTPUT_ATTEMPTS {
            settle_capture_backoff(&mut state, &no_output, Duration::from_secs(15));
            assert_eq!(state.no_output_attempts, attempt);
        }
        assert!(state.exhausted);
        assert_eq!(state.status, "unavailable");
        assert!(!state.ready());
        assert!(state.error.as_deref().unwrap().contains("回退到 PID Present"));

        let mut healthy = State {
            path: Some(PathBuf::from("verified-tool")),
            target: Some(42),
            restart_attempts: 3,
            no_output_attempts: 2,
            ..Default::default()
        };
        settle_capture_backoff(&mut healthy, &Ok(()), Duration::from_secs(31));
        assert_eq!(healthy.no_output_attempts, 0);
        assert_eq!(healthy.restart_attempts, 0);
        assert!(healthy.ready());
    }

    /// 清理未确认不是终点：重试确认停止后必须能恢复采集。
    #[test]
    fn cleanup_blocked_state_can_recover() {
        let mut state = State {
            path: Some(PathBuf::from("verified-tool")),
            target: Some(42),
            cleanup_blocked: true,
            cleanup_retry_at: Some(Instant::now()),
            session: Some("owned-session".into()),
            ..Default::default()
        };
        assert!(!state.ready());
        // 模拟周期性重试确认会话已不存在。
        state.cleanup_blocked = false;
        state.cleanup_retry_at = None;
        state.session = None;
        state.status = "starting";
        assert!(state.ready());
    }
}
