//! 后台硬件采样线程及其生命周期管理。
//!
//! 本模块不知道 Slint 控件或 UI 桥接模型：所有界面更新通过 `SamplerUi`
//! 注入（生产环境由 `app` 提供 Slint 适配器），因此 OSD 策略、采样、
//! 清理顺序与 `publish_settings` 锁序都能独立测试与演进。

use crate::hardware::game::{ForegroundApp, GamePolicy};
use crate::hardware::types::{normalize_game_path, HardwareOverview, MonitorSettings, RealtimeStats};
use crate::osd_model::OsdFrame;
use crate::osd_policy::{config_for, osd_frame_for};
use crate::{collector, hardware, osd, presentation, settings, trace::record};
use serde_json::json;
use std::{
    collections::VecDeque,
    fs::File,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Condvar, Mutex,
    },
    thread::JoinHandle,
    time::Duration,
};

/// 采集线程对界面层的唯一输出端口。
///
/// 返回 `false` 表示界面事件循环已退出，采样线程应立即收敛。
pub(crate) trait SamplerUi: Send + Sync + 'static {
    fn overview(&self, overview: &HardwareOverview) -> bool;
    fn readings(
        &self,
        stats: &RealtimeStats,
        history: [Vec<f32>; 2],
        gpu_available: bool,
    ) -> bool;
    fn osd_error(&self, error: String);
    fn clear_stale(&self, error: &str);
}

/// 采样线程启动所需的状态集合。
///
/// 字段全部由应用装配层显式注入，线程内部不查询全局 UI 对象。
pub(crate) struct SamplerContext {
    pub(crate) resources: std::path::PathBuf,
    pub(crate) game_capture: bool,
    pub(crate) forced_anchor: Option<u32>,
    pub(crate) active: Arc<Mutex<MonitorSettings>>,
    pub(crate) latest: Arc<Mutex<Option<RealtimeStats>>>,
    pub(crate) failure: Arc<Mutex<Option<String>>>,
    pub(crate) overview: Arc<Mutex<Option<HardwareOverview>>>,
    pub(crate) signal: Arc<(Mutex<bool>, Condvar)>,
    pub(crate) refresh: Arc<AtomicBool>,
    pub(crate) demand: Arc<AtomicBool>,
    pub(crate) force_osd: Arc<AtomicBool>,
    pub(crate) sender: osd::OverlaySender,
    pub(crate) trace: Option<File>,
    pub(crate) ui: Arc<dyn SamplerUi>,
    /// 待确认的疑似游戏（设置页提示用；不会触发 OSD 贴靠）。
    pub(crate) pending_candidate: Arc<Mutex<Option<ForegroundApp>>>,
    /// 最近一个非 NanoStat 前台应用（设置页“加入白名单”用）。
    pub(crate) recent_foreground: Arc<Mutex<Option<ForegroundApp>>>,
    /// 上述共享状态变化版本号，驱动设置页按需刷新。
    pub(crate) game_rev: Arc<AtomicU64>,
}

/// 采集线程收尾：记录失败原因、清空当前样本、通知界面，再执行清理。
///
/// 参数：`failure` 为共享的失败信息槽；`error` 为本次失败原因（可为 `None`）；
/// `clear` 清空界面样本；`notify` 把错误文本推给界面；`cleanup` 做实际清理。
/// 返回：`cleanup` 的返回值。
/// 注意：即使 `cleanup` 阻塞或失败，也必须先清样本再通知，否则界面会显示过期数据。
pub(crate) fn retire_sampler<T>(
    failure: &Mutex<Option<String>>,
    error: Option<&str>,
    clear: impl FnOnce(),
    notify: impl FnOnce(&str),
    cleanup: impl FnOnce() -> T,
) -> T {
    if let Some(error) = error {
        *failure.lock().unwrap_or_else(|p| p.into_inner()) = Some(error.to_owned());
    }
    // This ordering must hold even if cleanup blocks or fails.
    clear();
    if let Some(error) = error {
        notify(error);
    }
    cleanup()
}

/// 创建并启动 `native-hardware-sampler` 线程。
///
/// 返回的 `JoinHandle` 在线程内完成采集、OSD 更新、界面通知与退出清理，
/// 最终返回首个错误文本（成功为 `Ok(())`）。
pub(crate) fn spawn(context: SamplerContext) -> Result<JoinHandle<Result<(), String>>, String> {
    let SamplerContext {
        resources,
        game_capture,
        forced_anchor,
        active: run_settings,
        latest: samples,
        failure: failure_worker,
        overview: info_cache,
        signal: signal_worker,
        refresh: reload,
        demand: demand_worker,
        force_osd: runtime_osd,
        sender,
        mut trace,
        ui,
        pending_candidate,
        recent_foreground,
        game_rev,
    } = context;
    std::thread::Builder::new()
        .name("native-hardware-sampler".into())
        .spawn(move || -> Result<(), String> {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<(), String> {
                let info = collector::start(&resources, game_capture);
                record(&mut trace, || json!({"event":"collector-start","pid":std::process::id(),"elevated":info.elevated,"bridge_started":info.bridge_available,"presentmon_configured":info.presentmon_configured,"notices":info.notices}))?;
                let overview = hardware::get_hardware_overview();
                let mut gpu_available = overview.gpu.is_some();
                *info_cache.lock().unwrap_or_else(|p| p.into_inner()) = Some(overview.clone());
                if !ui.overview(&overview) {
                    return Err("主窗口事件循环已关闭".into());
                }
                let mut history: [VecDeque<f32>; 2] = std::array::from_fn(|_| VecDeque::new());
                loop {
                    if *signal_worker.0.lock().unwrap_or_else(|p| p.into_inner()) { break; }
                    // 主窗口隐藏且 OSD 关闭时没有消费者：暂停硬件轮询，显示窗口/打开 OSD 时由 UI 立即唤醒。
                    if !demand_worker.load(Ordering::Acquire) {
                        let guard = signal_worker.0.lock().unwrap_or_else(|p| p.into_inner());
                        if *guard { break; }
                        let _ = signal_worker.1.wait_timeout(guard, Duration::from_secs(5)).unwrap_or_else(|p| p.into_inner());
                        continue;
                    }
                    if reload.swap(false, Ordering::AcqRel) {
                        let overview = hardware::get_hardware_overview();
                        gpu_available = overview.gpu.is_some();
                        *info_cache.lock().unwrap_or_else(|p| p.into_inner()) = Some(overview.clone());
                        let _ = ui.overview(&overview);
                    }
                    // Hardware I/O is outside the gate; acquire the current settings
                    // only after collection and hold them through the actual update.
                    // 判定游戏前先读取当前白名单快照（不跨硬件 I/O 持锁）。
                    let (policy, excluded_paths) = settings::publish_settings(
                        &run_settings,
                        None,
                        |settings| {
                            (
                                GamePolicy::from_entries(&settings.game_whitelist),
                                settings.excluded_game_paths.clone(),
                            )
                        },
                    );
                    let foreground = hardware::game::foreground_snapshot_with_policy(&policy);
                    let mut game_state_changed = false;
                    if let Some(app) = foreground.app() {
                        // 最近前台应用只记录非桌面、非本程序的真实应用窗口。
                        if !foreground.desktop_active && foreground.pid.is_some() {
                            let mut recent = recent_foreground
                                .lock()
                                .unwrap_or_else(|p| p.into_inner());
                            if recent.as_ref() != Some(&app) {
                                *recent = Some(app.clone());
                                game_state_changed = true;
                            }
                        }
                        // 疑似游戏只做提示；用户点“忽略”后路径进入 excluded，不再重复提示。
                        if foreground.candidate {
                            let normalized = normalize_game_path(&app.path);
                            let ignored = !normalized.is_empty()
                                && excluded_paths.iter().any(|path| {
                                    normalize_game_path(path) == normalized
                                });
                            if !ignored {
                                let mut pending = pending_candidate
                                    .lock()
                                    .unwrap_or_else(|p| p.into_inner());
                                if pending.as_ref() != Some(&app) {
                                    *pending = Some(app.clone());
                                    game_state_changed = true;
                                }
                            }
                        }
                    }
                    // 用户已确认白名单后，自动清掉同一条疑似提示。
                    {
                        let mut pending = pending_candidate
                            .lock()
                            .unwrap_or_else(|p| p.into_inner());
                        if pending
                            .as_ref()
                            .is_some_and(|app| policy.allows(&app.exe, &app.path))
                        {
                            *pending = None;
                            game_state_changed = true;
                        }
                    }
                    if game_state_changed {
                        game_rev.fetch_add(1, Ordering::Release);
                    }
                    let stats = hardware::get_realtime_stats_with_snapshot(&foreground);
                    let (update, interval) = settings::publish_settings(&run_settings, None, |settings| {
                        *samples.lock().unwrap_or_else(|p| p.into_inner()) = Some(stats.clone());
                        // 每个采样周期重新取一次游戏窗口位置：窗口被拖动/缩放时面板能跟上。
                        let config = config_for(
                            settings,
                            Some(&stats),
                            runtime_osd.load(Ordering::Acquire),
                            forced_anchor,
                        );
                        let frame = osd_frame_for(
                            &config,
                            settings,
                            Some(&stats),
                            chrono::Utc::now().timestamp_millis(),
                        );
                        let update = sender.update(frame, config);
                        (update, settings.refresh_interval)
                    });
                    if let Err(e) = update {
                        ui.osd_error(format!("窗口更新失败：{e}"));
                    }
                    for (h, v) in history.iter_mut().zip([stats.cpu_usage, stats.gpu_usage]) {
                        if v.is_finite() && (0.0..=100.0).contains(&v) {
                            if h.len() >= 60 { h.pop_front(); }
                            h.push_back(v);
                        }
                    }
                    let h = std::array::from_fn(|i| history[i].iter().copied().collect::<Vec<_>>());
                    record(&mut trace, || json!({"event":"sample","stats":&stats}))?;
                    if !ui.readings(&stats, h, gpu_available) { break; }
                    let guard = signal_worker.0.lock().unwrap_or_else(|p| p.into_inner());
                    if *guard { break; }
                    let _ = signal_worker.1.wait_timeout(guard, Duration::from_millis(interval as u64)).unwrap_or_else(|p| p.into_inner());
                }
                Ok(())
            }));
            let result = match result {
                Ok(result) => result,
                Err(_) => Err("采集线程发生异常，旧数值已隐藏".into()),
            };
            let cleanup = retire_sampler(
                &failure_worker,
                result.as_ref().err().map(String::as_str),
                || {
                    settings::publish_settings(&run_settings, None, |settings| {
                        *samples.lock().unwrap_or_else(|p| p.into_inner()) = None;
                        let mut config = presentation::overlay_config(settings);
                        config.enabled = false;
                        let _ = sender.update(OsdFrame::default(), config);
                    });
                },
                |error| ui.clear_stale(error),
                collector::shutdown,
            );
            let _ = record(&mut trace, || json!({"event":"collector-stop","result":result.as_ref().err(),"cleanup_error":cleanup.as_ref().err()}));
            result.and(cleanup)
        })
        .map_err(|e| e.to_string())
}