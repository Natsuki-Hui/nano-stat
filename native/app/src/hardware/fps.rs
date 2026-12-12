//! 游戏帧率采集模块（ETW 无注入方案）。
//!
//! raw 通道统计目标 PID 的 D3D9 / DXGI Present_Start。它是应用 Present 速率，
//! 不是实际显示速率，也不保证所有 FG 实现下都等于「生成前的引擎渲染帧率」。
//! display 通道由独立 PresentMon 控制器归因到交换链或明确显示面；该来源与
//! PID Present 分离，无法归因、丢失或过期时保持缺测，绝不回退 raw。
//!
//! MMIOFlipMultiPlaneOverlay3 通常来自内核 PID 4，可能混入桌面、其他应用、
//! 显示器或平面；只保留全局速率诊断，不能通过 flip/Present ratio 推断 FG。
//! 本模块不注入进程、不修改游戏内存，但不承诺兼容所有反作弊策略。
//! ETW 实时监听需要管理员权限或相应的 Performance Log Users 权限。

use super::frame_stats::{is_fresh, FrameHistory, FrameMetrics};
use once_cell::sync::Lazy;
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::{GUID, PCWSTR};
use windows::Win32::Foundation::WIN32_ERROR;
use windows::Win32::System::Diagnostics::Etw::{
    CloseTrace, EnableTraceEx2, OpenTraceW, ProcessTrace, StartTraceW, StopTraceW,
    CONTROLTRACE_HANDLE, EVENT_RECORD, EVENT_TRACE_LOGFILEW, EVENT_TRACE_PROPERTIES,
    TRACE_LEVEL_INFORMATION,
};

const PROVIDER_D3D9: GUID = GUID::from_u128(0x783ACA0A_790E_4D7F_8451_AA850511C6B9);
const PROVIDER_DXGI: GUID = GUID::from_u128(0xCA11C036_0102_4A2D_A6AD_F03CFED5D3C9);
const D3D9_PRESENT_START: u16 = 0x0001;
const DXGI_PRESENT_START: u16 = 0x002A;
const PRESENT_KEYWORD: u64 = 0x8000000000000002;

/// 此类 flip 的 EventHeader PID 不能作为目标游戏 PID 使用。
const PROVIDER_DXGKRNL: GUID = GUID::from_u128(0x802EC45A_1E99_4B83_9920_87C98277BA9D);
const DXGKRNL_MMIOFLIP3_TASK: u16 = 234;
const DXGKRNL_MMIOFLIP3_ID: u16 = 386;
const PROVIDER_D3D11: GUID = GUID::from_u128(0xDB6F6DDB_AC77_4E88_8253_819DF9BBF140);
const PROVIDER_D3D12: GUID = GUID::from_u128(0x5D8087DD_3A9B_4F56_90DF_49196CDC4F11);

const EVENT_TRACE_CONTROL_ENABLE: u32 = 1;
const PROCESS_TRACE_MODE_REAL_TIME: u32 = 0x0100;
const PROCESS_TRACE_MODE_EVENT_RECORD: u32 = 0x10000000;
/// 保留 ClientContext=1 的 QPC 原始时间，禁止 ProcessTrace 默认转换为 FILETIME。
const PROCESS_TRACE_MODE_RAW_TIMESTAMP: u32 = 0x1000;
const TRACE_PROCESS_MODE: u32 = PROCESS_TRACE_MODE_REAL_TIME
    | PROCESS_TRACE_MODE_EVENT_RECORD
    | PROCESS_TRACE_MODE_RAW_TIMESTAMP;

static SESSION_NAME: Lazy<Vec<u16>> = Lazy::new(|| {
    // 每个进程/启动时刻独立命名：强杀残留不阻断下一实例，也不抢占其他探针。
    format!("NanoStat-FPS-Trace-{}-{}", std::process::id(), qpc_now())
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect()
});

#[derive(Clone, Copy, Debug, PartialEq)]
enum EventKind {
    PresentD3d9,
    PresentDxgi,
    RuntimeD3d11,
    RuntimeD3d12,
    DiagnosticFlip,
}

/// 先分类再过滤 PID，D3D11/12 非 Present 事件也必须能进入 API 判别分支。
fn classify_event(provider: GUID, id: u16, task: u16) -> Option<EventKind> {
    if provider == PROVIDER_D3D9 && id == D3D9_PRESENT_START {
        Some(EventKind::PresentD3d9)
    } else if provider == PROVIDER_DXGI && id == DXGI_PRESENT_START {
        Some(EventKind::PresentDxgi)
    } else if provider == PROVIDER_D3D11 {
        Some(EventKind::RuntimeD3d11)
    } else if provider == PROVIDER_D3D12 {
        Some(EventKind::RuntimeD3d12)
    } else if provider == PROVIDER_DXGKRNL
        && task == DXGKRNL_MMIOFLIP3_TASK
        && id == DXGKRNL_MMIOFLIP3_ID
    {
        Some(EventKind::DiagnosticFlip)
    } else {
        None
    }
}

#[derive(Default)]
struct ProviderHits {
    d3d9: Option<u64>,
    present: Option<u64>,
    d3d11: Option<u64>,
    d3d12: Option<u64>,
}

/// 最近三秒的目标提供程序活动；一次硬件探测不能永久锁存为当前图形接口。
fn provider_activity_fresh(last: Option<u64>, frequency: u64, now: u64) -> bool {
    frequency > 0
        && last
            .and_then(|timestamp| now.checked_sub(timestamp))
            .is_some_and(|age| age <= frequency.saturating_mul(3))
}

/// PID、缓冲、命中与结算结果共用一把锁，切 PID 不会与旧 PID 结算交错发布。
struct FpsState {
    target_pid: u32,
    /// 切 PID 的 QPC 边界，阻止 ETW 批量投递的旧事件重新污染新目标。
    minimum_timestamp: u64,
    window_start: Instant,
    raw_history: FrameHistory,
    diagnostic_flips: FrameHistory,
    raw: FrameMetrics,
    raw_sample_timestamp: Option<u64>,
    /// 预留可信显示通道；当前没有归因后的上屏事件生产者，保持缺测。
    display: FrameMetrics,
    display_sample_timestamp: Option<u64>,
    hits: ProviderHits,
    present_threads: HashMap<u32, usize>,
}

impl FpsState {
    /// 创建不含任何目标或样本的独立统计状态。
    fn new(now: Instant) -> Self {
        Self {
            target_pid: 0,
            minimum_timestamp: 0,
            window_start: now,
            raw_history: FrameHistory::default(),
            diagnostic_flips: FrameHistory::default(),
            raw: FrameMetrics::default(),
            raw_sample_timestamp: None,
            display: FrameMetrics::default(),
            display_sample_timestamp: None,
            hits: ProviderHits::default(),
            present_threads: HashMap::new(),
        }
    }

    /// 目标变化时原子替换全部统计状态并建立事件时间边界。
    fn set_target(&mut self, pid: u32, timestamp: u64, now: Instant) {
        if self.target_pid == pid {
            return;
        }
        *self = Self::new(now);
        self.target_pid = pid;
        self.minimum_timestamp = timestamp;
    }

    /// 接收分类后的事件，仅保留目标活动与单独的全局诊断样本。
    fn record_event(&mut self, kind: EventKind, pid: u32, thread: u32, timestamp: u64) {
        if timestamp <= self.minimum_timestamp {
            return;
        }
        if kind == EventKind::DiagnosticFlip {
            // 只进入诊断缓冲，不进入 display，也不参与任何 FG 比率判别。
            self.diagnostic_flips.push(timestamp);
            return;
        }
        // None/0 表示无可信目标；不能把「无目标」或「目标没帧」变成全局游戏 FPS。
        if self.target_pid == 0 || pid != self.target_pid {
            return;
        }
        match kind {
            EventKind::RuntimeD3d11 => self.hits.d3d11 = Some(timestamp),
            EventKind::RuntimeD3d12 => self.hits.d3d12 = Some(timestamp),
            EventKind::PresentD3d9 | EventKind::PresentDxgi => {
                if kind == EventKind::PresentD3d9 {
                    self.hits.d3d9 = Some(timestamp);
                }
                self.hits.present = Some(timestamp);
                if self.raw_history.push(timestamp) {
                    let count = self.present_threads.entry(thread).or_insert(0);
                    *count = count.saturating_add(1);
                }
            }
            EventKind::DiagnosticFlip => unreachable!(),
        }
    }

    /// 按结算周期发布同一目标的统计快照，缺测不自动切换来源。
    fn settle(&mut self, frequency: u64, timestamp: u64, now: Instant) {
        if now.saturating_duration_since(self.window_start) < Duration::from_secs(1) {
            return;
        }
        self.window_start = now;
        self.raw = if self.target_pid != 0 {
            self.raw_history.metrics(frequency, timestamp)
        } else {
            FrameMetrics::default()
        };
        self.raw_sample_timestamp = self.raw_history.last_timestamp();
        // 未实现目标进程/交换链上屏关联，不能拿全局 flip 或 raw 伪装生成后统计。
        self.display = FrameMetrics::default();
        self.display_sample_timestamp = None;
    }

    /// 读取尚未过期的原始通道结算快照。
    fn raw_metrics(&self, frequency: u64, timestamp: u64) -> FrameMetrics {
        // 读取也检查结算样本时效：即使调用方暂时不 settle，也不会永久显示旧值。
        if self.target_pid != 0 && is_fresh(self.raw_sample_timestamp, frequency, timestamp) {
            self.raw
        } else {
            FrameMetrics::default()
        }
    }

    /// 读取可信显示通道快照；目前无生产者，保持缺测。
    #[cfg(test)]
    fn display_metrics(&self, frequency: u64, timestamp: u64) -> FrameMetrics {
        if self.target_pid != 0 && is_fresh(self.display_sample_timestamp, frequency, timestamp) {
            self.display
        } else {
            FrameMetrics::default()
        }
    }
}

struct FpsShared {
    state: Mutex<FpsState>,
}

static SHARED: Lazy<FpsShared> = Lazy::new(|| FpsShared {
    state: Mutex::new(FpsState::new(Instant::now())),
});
/// 失败重试至少间隔十秒，避免无权限/同名冲突时每轮监控都重建会话。
const MONITOR_RETRY_INTERVAL: Duration = Duration::from_secs(10);

/// 只记录本进程成功创建的会话，绝不按名字接管未知所有者的同名会话。
#[derive(Default)]
struct MonitorControl {
    trace_handle: Option<CONTROLTRACE_HANDLE>,
    diagnostic_enabled: bool,
    last_diagnostic_attempt: Option<Instant>,
    stop_requested: bool,
    last_attempt: Option<Instant>,
}

impl MonitorControl {
    /// 判断失败后的启动重试是否已过节流窗口。
    fn can_attempt(&self, now: Instant) -> bool {
        self.last_attempt.map_or(true, |last| {
            now.saturating_duration_since(last) >= MONITOR_RETRY_INTERVAL
        })
    }
}

static MONITOR: Lazy<Mutex<MonitorControl>> = Lazy::new(|| Mutex::new(MonitorControl::default()));

static QPC_FREQ: Lazy<u64> = Lazy::new(|| unsafe {
    let mut frequency = 0i64;
    if windows::Win32::System::Performance::QueryPerformanceFrequency(&mut frequency).is_ok()
        && frequency > 0
    {
        frequency as u64
    } else {
        0
    }
});

/// 查询当前 QPC 时间戳，查询失败返回零以使数据缺测。
fn qpc_now() -> u64 {
    unsafe {
        let mut timestamp = 0i64;
        if windows::Win32::System::Performance::QueryPerformanceCounter(&mut timestamp).is_ok()
            && timestamp > 0
        {
            timestamp as u64
        } else {
            0
        }
    }
}

/// ETW 回调：无关 GPU 调度事件在加锁前返回；相关状态在同一锁内更新。
unsafe extern "system" fn on_event(record: *mut EVENT_RECORD) {
    if record.is_null() {
        return;
    }
    let record = &*record;
    let header = &record.EventHeader;
    let Some(kind) = classify_event(
        header.ProviderId,
        header.EventDescriptor.Id,
        header.EventDescriptor.Task,
    ) else {
        return;
    };
    let shared = record.UserContext as *const FpsShared;
    if shared.is_null() || header.TimeStamp <= 0 {
        return;
    }
    let shared = &*shared;
    // 不让互斥锁中毒导致 extern 回调 panic 越过 FFI 边界。
    if let Ok(mut state) = shared.state.lock() {
        state.record_event(
            kind,
            header.ProcessId,
            header.ThreadId,
            header.TimeStamp as u64,
        );
    }
}

/// 设置目标 PID。None（或 0）表示缺少目标，不启用全局 Present 回退。
/// 与回调/结算共用锁，清空 raw/display、API 标记与诊断；QPC 边界拒绝旧批次。
pub fn set_target_pid(pid: Option<u32>) {
    let mut state = SHARED.state.lock().unwrap();
    state.set_target(pid.unwrap_or(0), qpc_now(), Instant::now());
}

/// 每秒更新统计快照；事件发生时刻而非 ETW 到达计数决定帧率。
pub fn settle_fps() {
    // 主入口定期结算，同时为失败/意外退出的生产监听提供限频重试机会。
    ensure_fps_monitor();
    let mut state = SHARED.state.lock().unwrap();
    state.settle(*QPC_FREQ, qpc_now(), Instant::now());
}

/// 在共享锁内读取原始通道及其样本时效。
fn raw_metrics() -> FrameMetrics {
    let state = SHARED.state.lock().unwrap();
    state.raw_metrics(*QPC_FREQ, qpc_now())
}

/// 常规 FPS 保留 raw 意义；调用方根据明确的 FG 状态选择通道。
pub fn get_fps() -> Option<f64> {
    get_fps_raw()
}

/// 目标 PID Present 速率；不保证是 FG 前渲染速率。
pub fn get_fps_raw() -> Option<f64> {
    raw_metrics().fps
}

/// raw 通道 p99 帧间隔倒数；至少 100 个有效间隔。
pub fn get_fps_1pct() -> Option<f64> {
    raw_metrics().fps_1pct
}

/// raw 通道 p99.9 帧间隔倒数；至少 1000 个有效间隔。
pub fn get_fps_01pct() -> Option<f64> {
    raw_metrics().fps_01pct
}

/// raw 通道保留历史的平均帧间隔（ms），不是 GPU 渲染耗时。
pub fn get_frame_time() -> Option<f64> {
    raw_metrics().frame_time_ms
}

/// 读取 PresentMon 归因的目标显示速率，缺测/丢失不回退原始通道。
pub fn get_display_fps() -> Option<f64> {
    super::presentmon::snapshot().fps
}

/// 归因显示通道 p99 帧间隔倒数，不回退 raw。
pub fn get_display_fps_1pct() -> Option<f64> {
    super::presentmon::snapshot().fps_1pct
}

/// 归因显示通道 p99.9 帧间隔倒数，不回退 raw。
pub fn get_display_fps_01pct() -> Option<f64> {
    super::presentmon::snapshot().fps_01pct
}

/// 归因显示通道平均帧间隔（ms），不回退 raw。
pub fn get_display_frame_time() -> Option<f64> {
    super::presentmon::snapshot().frame_time
}

/// 目标 PID 最近三秒是否出现 D3D9 Present 活动；不是主渲染链路证明。
pub fn d3d9_provider_hit() -> bool {
    let state = SHARED.state.lock().unwrap();
    provider_activity_fresh(state.hits.d3d9, *QPC_FREQ, qpc_now())
}

/// 目标 PID 最近三秒是否出现 Present 活动；仅作 API 降级线索。
pub fn present_provider_hit() -> bool {
    let state = SHARED.state.lock().unwrap();
    provider_activity_fresh(state.hits.present, *QPC_FREQ, qpc_now())
}

/// 目标 PID 最近三秒是否出现 D3D11 运行时活动；不保证该 API 是唯一后端。
pub fn d3d11_provider_hit() -> bool {
    let state = SHARED.state.lock().unwrap();
    provider_activity_fresh(state.hits.d3d11, *QPC_FREQ, qpc_now())
}

/// 目标 PID 最近三秒是否出现 D3D12 运行时活动；不永久锁存一次探测事件。
pub fn d3d12_provider_hit() -> bool {
    let state = SHARED.state.lock().unwrap();
    provider_activity_fresh(state.hits.d3d12, *QPC_FREQ, qpc_now())
}

/// 全局 flip 事件率（约 2 秒窗口），仅供 probes 诊断，非目标进程显示 FPS。
#[doc(hidden)]
#[allow(dead_code)]
pub fn diag_flip_fps() -> Option<f64> {
    let state = SHARED.state.lock().unwrap();
    state.diagnostic_flips.metrics(*QPC_FREQ, qpc_now()).fps
}

/// 目标进程 Present 按线程计数快照（降序，最多 8 条），仅诊断，不推断 FG。
#[doc(hidden)]
#[allow(dead_code)]
pub fn diag_present_threads() -> Vec<(u32, usize)> {
    let state = SHARED.state.lock().unwrap();
    let mut rows: Vec<(u32, usize)> = state
        .present_threads
        .iter()
        .map(|(&thread, &count)| (thread, count))
        .collect();
    rows.sort_by(|a, b| b.1.cmp(&a.1));
    rows.truncate(8);
    rows
}

/// 根据成功创建的控制句柄停止本进程会话，绝不按名字清理未知所有者。
unsafe fn stop_owned_trace(trace_handle: CONTROLTRACE_HANDLE) {
    // StopTrace 也可能写回会话名，缓冲尾部必须预留名称空间。
    let header_bytes = std::mem::size_of::<EVENT_TRACE_PROPERTIES>();
    let total = header_bytes + SESSION_NAME.len() * 2;
    let mut buffer = vec![0u8; total];
    let properties = buffer.as_mut_ptr() as *mut EVENT_TRACE_PROPERTIES;
    (*properties).Wnode.BufferSize = total as u32;
    (*properties).LoggerNameOffset = header_bytes as u32;
    let _ = StopTraceW(trace_handle, PCWSTR::null(), properties);
}

/// 停止本进程持有的会话。保留兼容函数名，不再夺取同名会话或清理跨进程残留。
/// 进程被强杀留下的未知会话需要用户确认所有者后显式清理。
pub fn stop_all_trace_sessions() {
    let mut monitor = MONITOR.lock().unwrap();
    monitor.stop_requested = true;
    if let Some(trace_handle) = monitor.trace_handle {
        unsafe { stop_owned_trace(trace_handle) };
        // 等消费者退出并关闭句柄后再释放所有权，防止旧消费者与新启动交错。
    }
}

/// 启用单个提供程序，失败仅报告错误，不假装已经采集到数据。
unsafe fn enable_provider(
    trace_handle: CONTROLTRACE_HANDLE,
    provider: GUID,
    keywords: u64,
) -> bool {
    let status = EnableTraceEx2(
        trace_handle,
        &provider,
        EVENT_TRACE_CONTROL_ENABLE,
        TRACE_LEVEL_INFORMATION as u8,
        keywords,
        0,
        0,
        None,
    );
    if status != WIN32_ERROR(0) {
        eprintln!("ETW 提供程序 {provider:?} 启用失败：{}", status.0);
    }
    status == WIN32_ERROR(0)
}

/// 启动生产 FPS 监听（幂等、失败限频重试），不订阅诊断用 DxgKrnl 全量事件。
pub fn ensure_fps_monitor() {
    ensure_monitor(false);
}

/// 诊断探针显式启用全局 flip 事件；开销可能很高，不属于生产监听默认路径。
/// 与主应用同名会话冲突时仅报告失败，不接管其他进程的会话。
#[doc(hidden)]
#[allow(dead_code)]
pub fn ensure_fps_diagnostic_monitor() {
    ensure_monitor(true);
}

/// 串行创建/启用会话；成功后由消费者线程负责关闭并释放本进程控制句柄。
fn ensure_monitor(diagnostic: bool) {
    let mut monitor = MONITOR.lock().unwrap();
    if monitor.stop_requested {
        return;
    }
    if let Some(trace_handle) = monitor.trace_handle {
        let now = Instant::now();
        let diagnostic_due = monitor.last_diagnostic_attempt.map_or(true, |last| {
            now.saturating_duration_since(last) >= MONITOR_RETRY_INTERVAL
        });
        if diagnostic && !monitor.diagnostic_enabled && diagnostic_due {
            monitor.last_diagnostic_attempt = Some(now);
            unsafe {
                monitor.diagnostic_enabled =
                    enable_provider(trace_handle, PROVIDER_DXGKRNL, u64::MAX);
            }
        }
        return;
    }
    let now = Instant::now();
    if !monitor.can_attempt(now) {
        return;
    }
    monitor.last_attempt = Some(now);

    unsafe {
        // 会话由本进程创建成功后才获得清理权；同名冲突时绝不先 Stop 再抢占。
        let name_bytes = SESSION_NAME.len() * 2;
        let total = std::mem::size_of::<EVENT_TRACE_PROPERTIES>() + name_bytes;
        let mut buffer = vec![0u8; total];
        let props = buffer.as_mut_ptr() as *mut EVENT_TRACE_PROPERTIES;
        (*props).Wnode.BufferSize = total as u32;
        (*props).Wnode.ClientContext = 1;
        (*props).BufferSize = 64;
        (*props).MinimumBuffers = 2;
        (*props).MaximumBuffers = 16;
        (*props).LogFileMode = PROCESS_TRACE_MODE_REAL_TIME;
        (*props).FlushTimer = 1;
        (*props).LoggerNameOffset = 0;

        let session_name = PCWSTR(SESSION_NAME.as_ptr());
        let mut trace_handle = CONTROLTRACE_HANDLE::default();
        let status = StartTraceW(&mut trace_handle, session_name, props);
        if status != WIN32_ERROR(0) {
            eprintln!(
                "ETW 会话创建失败：{}；十秒后允许重试，同名冲突需先关闭原应用",
                status.0
            );
            return;
        }

        // 任一 Present 提供程序可用即可采样；两者皆失败时清理本次会话以便重试。
        let d3d9 = enable_provider(trace_handle, PROVIDER_D3D9, PRESENT_KEYWORD);
        let dxgi = enable_provider(trace_handle, PROVIDER_DXGI, PRESENT_KEYWORD);
        if !d3d9 && !dxgi {
            stop_owned_trace(trace_handle);
            return;
        }
        let _ = enable_provider(trace_handle, PROVIDER_D3D11, u64::MAX);
        let _ = enable_provider(trace_handle, PROVIDER_D3D12, u64::MAX);
        if diagnostic {
            monitor.last_diagnostic_attempt = Some(now);
        }
        monitor.diagnostic_enabled =
            diagnostic && enable_provider(trace_handle, PROVIDER_DXGKRNL, u64::MAX);

        let mut logfile: EVENT_TRACE_LOGFILEW = std::mem::zeroed();
        logfile.LoggerName = windows::core::PWSTR(SESSION_NAME.as_ptr() as *mut u16);
        logfile.Anonymous1.ProcessTraceMode = TRACE_PROCESS_MODE;
        logfile.Anonymous2.EventRecordCallback = Some(on_event);
        logfile.Context = &*SHARED as *const FpsShared as *mut c_void;
        let process_handle = OpenTraceW(&mut logfile);
        if process_handle.Value == u64::MAX {
            stop_owned_trace(trace_handle);
            monitor.diagnostic_enabled = false;
            eprintln!("ETW 消费者打开失败；已清理本进程刚创建的会话，十秒后允许重试");
            return;
        }

        monitor.trace_handle = Some(trace_handle);
        let spawned = std::thread::Builder::new()
            .name("nanostat-fps-etw".into())
            .spawn(move || {
                let _ = ProcessTrace(&[process_handle], None, None);
                let _ = CloseTrace(process_handle);
                let mut monitor = MONITOR.lock().unwrap();
                if monitor
                    .trace_handle
                    .is_some_and(|owned| owned.Value == trace_handle.Value)
                {
                    if !monitor.stop_requested {
                        stop_owned_trace(trace_handle);
                    }
                    monitor.trace_handle = None;
                    monitor.diagnostic_enabled = false;
                    monitor.last_attempt = Some(Instant::now());
                }
            });
        if let Err(error) = spawned {
            let _ = CloseTrace(process_handle);
            stop_owned_trace(trace_handle);
            monitor.trace_handle = None;
            monitor.diagnostic_enabled = false;
            eprintln!("ETW 消费线程启动失败：{error}；十秒后允许重试");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FREQ: u64 = 1_000_000;

    /// 真实消费者必须保留 QPC；仅控制端 ClientContext=1 仍会被默认转换为系统时间。
    #[test]
    fn consumer_keeps_raw_qpc_timestamp_domain() {
        assert_eq!(
            TRACE_PROCESS_MODE & PROCESS_TRACE_MODE_RAW_TIMESTAMP,
            0x1000
        );
        assert_ne!(TRACE_PROCESS_MODE & PROCESS_TRACE_MODE_EVENT_RECORD, 0);
        assert_ne!(TRACE_PROCESS_MODE & PROCESS_TRACE_MODE_REAL_TIME, 0);
    }

    /// 测试工具：向指定状态提交等间隔 Present，返回末帧时间戳。
    fn record_frames(state: &mut FpsState, pid: u32, first: u64, intervals: usize) -> u64 {
        for index in 0..=intervals {
            state.record_event(
                EventKind::PresentDxgi,
                pid,
                1,
                first + index as u64 * 10_000,
            );
        }
        first + intervals as u64 * 10_000
    }

    /// 验证运行时活动在三秒后失效，未来样本和无效时钟不能命中。
    #[test]
    fn provider_activity_expires_instead_of_latching_forever() {
        assert!(provider_activity_fresh(Some(FREQ), FREQ, 4 * FREQ));
        assert!(!provider_activity_fresh(Some(FREQ), FREQ, 4 * FREQ + 1));
        assert!(!provider_activity_fresh(Some(FREQ), FREQ, FREQ - 1));
        assert!(!provider_activity_fresh(Some(FREQ), 0, FREQ));
        assert!(!provider_activity_fresh(None, FREQ, FREQ));
    }

    /// 验证启动失败不永久锁存，但十秒节流窗口内不能重复创建。
    #[test]
    fn monitor_failure_retry_is_rate_limited() {
        let now = Instant::now();
        let mut monitor = MonitorControl::default();
        assert!(monitor.can_attempt(now));
        monitor.last_attempt = Some(now);
        assert!(!monitor.can_attempt(now + Duration::from_secs(9)));
        assert!(monitor.can_attempt(now + Duration::from_secs(10)));
        assert!(monitor.trace_handle.is_none());
    }

    #[test]
    /// 验证非 Present 的运行时事件仍能进入提供程序判别。
    fn runtime_events_are_classified_without_present_ids() {
        assert_eq!(
            classify_event(PROVIDER_D3D11, 999, 0),
            Some(EventKind::RuntimeD3d11)
        );
        assert_eq!(
            classify_event(PROVIDER_D3D12, 999, 0),
            Some(EventKind::RuntimeD3d12)
        );
        assert_eq!(classify_event(PROVIDER_DXGI, 999, 0), None);
    }

    #[test]
    /// 验证运行时活动仅属于目标 PID，切目标后清空。
    fn provider_hits_are_target_only_and_reset_with_pid() {
        let now = Instant::now();
        let mut state = FpsState::new(now);
        state.record_event(EventKind::RuntimeD3d11, 42, 1, 100);
        assert!(state.hits.d3d11.is_none());
        state.set_target(42, 200, now);
        state.record_event(EventKind::RuntimeD3d11, 43, 1, 300);
        state.record_event(EventKind::RuntimeD3d12, 42, 1, 199);
        assert!(state.hits.d3d11.is_none() && state.hits.d3d12.is_none());
        state.record_event(EventKind::RuntimeD3d11, 42, 1, 301);
        state.record_event(EventKind::RuntimeD3d12, 42, 1, 302);
        assert!(state.hits.d3d11.is_some() && state.hits.d3d12.is_some());
        assert!(state.hits.present.is_none());
        state.set_target(43, 400, now);
        assert!(state.hits.d3d11.is_none() && state.hits.d3d12.is_none());
    }

    #[test]
    /// 验证 PID 切换清空全部快照并拒绝旧批次。
    fn switching_pid_clears_all_metrics_and_rejects_delayed_events() {
        let now = Instant::now();
        let mut state = FpsState::new(now);
        state.set_target(42, 1, now);
        let last = record_frames(&mut state, 42, FREQ, 1000);
        state.settle(FREQ, last, now + Duration::from_secs(1));
        assert_eq!(state.raw_metrics(FREQ, last).fps, Some(100.0));
        assert!(state.raw_metrics(FREQ, last).fps_01pct.is_some());
        state.set_target(43, last + 10, now + Duration::from_secs(2));
        assert_eq!(state.raw_metrics(FREQ, last + 10), FrameMetrics::default());
        assert!(state.present_threads.is_empty());
        assert!(state.hits.present.is_none());
        state.record_event(EventKind::PresentDxgi, 42, 1, last + 20);
        state.record_event(EventKind::PresentDxgi, 43, 1, last);
        assert_eq!(state.raw_history.last_timestamp(), None);
        // 快速切回相同 PID 也必须拒绝切换前的旧批次。
        state.set_target(42, last + 100, now + Duration::from_secs(3));
        state.record_event(EventKind::PresentDxgi, 42, 1, last + 50);
        assert_eq!(state.raw_history.last_timestamp(), None);
    }

    #[test]
    /// 验证全局 flip 只影响诊断，不填充任何游戏统计通道。
    fn global_flips_never_populate_display_or_raw() {
        let now = Instant::now();
        let mut state = FpsState::new(now);
        state.set_target(42, 1, now);
        for index in 0..=1000 {
            state.record_event(EventKind::DiagnosticFlip, 4, 1, FREQ + index * 10_000);
        }
        let last = state.diagnostic_flips.last_timestamp().unwrap();
        state.settle(FREQ, last, now + Duration::from_secs(1));
        assert_eq!(state.diagnostic_flips.metrics(FREQ, last).fps, Some(100.0));
        assert_eq!(state.display_metrics(FREQ, last), FrameMetrics::default());
        assert_eq!(state.raw_metrics(FREQ, last), FrameMetrics::default());
        record_frames(&mut state, 42, FREQ, 1000);
        state.settle(FREQ, last, now + Duration::from_secs(2));
        assert!(state.raw_metrics(FREQ, last).fps.is_some());
        assert_eq!(state.display_metrics(FREQ, last), FrameMetrics::default());
    }

    #[test]
    /// 验证并发旧 PID 回调和结算不能污染新目标。
    fn concurrent_old_pid_events_and_settlement_cannot_publish_into_new_pid() {
        use std::sync::{Arc, Barrier};

        let now = Instant::now();
        let state = Arc::new(Mutex::new(FpsState::new(now)));
        state.lock().unwrap().set_target(42, 1, now);
        let barrier = Arc::new(Barrier::new(3));
        std::thread::scope(|scope| {
            let callback_state = Arc::clone(&state);
            let callback_barrier = Arc::clone(&barrier);
            scope.spawn(move || {
                callback_barrier.wait();
                let mut state = callback_state.lock().unwrap();
                let last = record_frames(&mut state, 42, FREQ, 1000);
                state.settle(FREQ, last, now + Duration::from_secs(1));
            });
            let setter_state = Arc::clone(&state);
            let setter_barrier = Arc::clone(&barrier);
            scope.spawn(move || {
                setter_barrier.wait();
                setter_state.lock().unwrap().set_target(
                    43,
                    12 * FREQ,
                    now + Duration::from_secs(2),
                );
            });
            barrier.wait();
        });
        let state = state.lock().unwrap();
        assert_eq!(state.target_pid, 43);
        assert_eq!(state.raw_history.last_timestamp(), None);
        assert_eq!(state.raw_metrics(FREQ, 12 * FREQ), FrameMetrics::default());
        assert!(state.hits.present.is_none());
    }

    #[test]
    /// 验证无新帧时过期缺测，不自动回退全局。
    fn expiry_and_zero_frames_do_not_switch_to_global_collection() {
        let now = Instant::now();
        let mut state = FpsState::new(now);
        state.set_target(42, 1, now);
        let last = record_frames(&mut state, 42, FREQ, 100);
        state.settle(FREQ, last, now + Duration::from_secs(1));
        assert!(state.raw_metrics(FREQ, last).fps.is_some());
        // 即使不再次结算，读取时也必须检查过期。
        assert_eq!(
            state.raw_metrics(FREQ, last + 2 * FREQ + 1),
            FrameMetrics::default()
        );
        for seconds in 2..=5 {
            state.record_event(EventKind::PresentDxgi, 43, 1, last + seconds * FREQ);
            state.settle(
                FREQ,
                last + seconds * FREQ,
                now + Duration::from_secs(seconds),
            );
        }
        assert_eq!(state.target_pid, 42);
        assert_eq!(
            state.raw_metrics(FREQ, last + 5 * FREQ),
            FrameMetrics::default()
        );
        state.set_target(0, last + 6 * FREQ, now + Duration::from_secs(6));
        record_frames(&mut state, 43, last + 7 * FREQ, 100);
        assert_eq!(state.raw_history.last_timestamp(), None);
    }
}
