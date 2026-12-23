use crate::hardware::types::{HardwareOverview, MonitorSettings, OsdScope, RealtimeStats};
use crate::{
    collector, hardware, launch_paths, native_ui, osd, presentation, settings, ui_bridge, AppData,
    MainWindow, MonitorData, NativeTray, Options, Theme,
};
use serde_json::json;
use slint::ComponentHandle;
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    fs::{File, OpenOptions},
    io::Write,
    rc::Rc,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Condvar, Mutex,
    },
    time::Duration,
};

// Publication lock order: active -> latest (copy, then release) -> OSD sender.
// No UI callback/property setter may run while either mutex is held.
fn publish_settings<T>(
    active: &Mutex<MonitorSettings>,
    replacement: Option<MonitorSettings>,
    publish: impl FnOnce(&MonitorSettings) -> T,
) -> T {
    let mut current = active.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(replacement) = replacement {
        *current = replacement;
    }
    publish(&current)
}

struct DraftCheckpoint {
    settings: MonitorSettings,
    was_dirty: bool,
}
impl DraftCheckpoint {
    /// 把新设置写进草稿并标记为脏，同时留下可用于回滚的快照。
    ///
    /// 参数：`draft` 为界面草稿，`dirty` 为脏标记，`next` 为要应用的新设置。
    /// 返回：改动前的快照，供 `finish` 在保存失败时回滚。
    fn apply(draft: &RefCell<MonitorSettings>, dirty: &Cell<bool>, next: MonitorSettings) -> Self {
        let before = Self {
            settings: draft.borrow().clone(),
            was_dirty: dirty.get(),
        };
        *draft.borrow_mut() = next;
        dirty.set(true);
        before
    }
    /// 根据保存结果决定保留新草稿还是回滚到改动前状态。
    ///
    /// 参数：`saved` 为是否已成功落盘；`draft`/`dirty` 为要恢复的目标。
    /// 返回：原样返回 `saved`，方便直接作为保存结果使用。
    fn finish(self, saved: bool, draft: &RefCell<MonitorSettings>, dirty: &Cell<bool>) -> bool {
        if !saved {
            *draft.borrow_mut() = self.settings;
            dirty.set(self.was_dirty);
        }
        saved
    }
}

/// 执行一次“先保存、再退出”的请求。
///
/// 参数：`flush` 负责保存（返回是否成功），`recover` 在保存失败时恢复窗口，`quit` 真正退出。
/// 返回：成功退出为 `true`；保存失败为 `false`，此时窗口必须保持可用。
/// 注意：顺序是硬约束——保存失败绝不能走到退出，否则用户改动会静默丢失。
fn request_exit(flush: impl FnOnce() -> bool, recover: impl FnOnce(), quit: impl FnOnce()) -> bool {
    if !flush() {
        recover();
        return false;
    }
    quit();
    true
}

/// 采集线程收尾：记录失败原因、清空当前样本、通知界面，再执行清理。
///
/// 参数：`failure` 为共享的失败信息槽；`error` 为本次失败原因（可为 `None`）；
/// `clear` 清空界面样本；`notify` 把错误文本推给界面；`cleanup` 做实际清理。
/// 返回：`cleanup` 的返回值。
/// 注意：即使 `cleanup` 阻塞或失败，也必须先清样本再通知，否则界面会显示过期数据。
fn retire_sampler<T>(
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

/// 决定界面是否要显示“数据不可信”的提示。
///
/// 参数：`fresh` 为样本新鲜度（`None` 表示还没有样本），`failure` 为采集失败原因。
/// 返回：需要提示时返回文案，否则为 `None`。
/// 注意：启动初期没有样本不算失败，不能误报成采集故障。
fn stale_message(fresh: Option<bool>, failure: Option<&str>) -> Option<&str> {
    if let Some(error) = failure {
        Some(error)
    } else if fresh == Some(false) {
        Some("样本过期，等待采集恢复")
    } else {
        None // No sample at startup is not a collector failure.
    }
}

/// 按用户选择的显示范围决定是否显示 OSD。
///
/// `requested` 对应用户设置里的 OSD 开关；`forced` 为诊断用强制显示
/// （`--show-osd` / `--osd-anchor-pid`），不写回用户配置。
fn osd_enabled_for(
    stats: Option<&RealtimeStats>,
    requested: bool,
    forced: bool,
    scope: OsdScope,
) -> bool {
    forced
        || (requested
            && stats.is_some_and(|s| match scope {
                OsdScope::GameOnly => s.is_game_active,
                OsdScope::GameAndDesktop => s.is_game_active || s.desktop_active,
                OsdScope::Always => true,
            }))
}

/// 返回 OSD 要贴住的窗口客户区。
///
/// 只有检测到游戏窗口时才锚定到游戏程序窗口客户区并紧贴游戏窗口顶部；
/// 普通软件、应用与桌面一律返回 `None`，直接使用整块显示器并紧贴屏幕
/// 顶部居中。`forced` 是 `--osd-anchor-pid` 诊断目标。
fn anchor_for(
    stats: Option<&RealtimeStats>,
    forced: Option<u32>,
) -> Option<osd::Anchor> {
    if let Some(pid) = forced {
        return osd::window_client_rect(pid);
    }
    let stats = stats?;
    if stats.is_game_active {
        return stats.game_pid.and_then(osd::window_client_rect);
    }
    None
}

/// 非游戏程序与桌面始终把 OSD 固定在屏幕顶部居中，不随位置设置或前台窗口漂移。
fn force_top_center_for_non_game(
    config: &mut osd::OverlayConfig,
    stats: Option<&RealtimeStats>,
) {
    if stats.is_some_and(|s| !s.is_game_active) {
        config.position = osd::OverlayPosition::TopCenter;
    }
}

/// 当前激活的游戏是否已识别出受支持的图形渲染模式。
///
/// 参数：`stats` 为最近一次硬件采样，`None` 或非游戏场景返回 `false`。
fn render_mode_detected(stats: Option<&RealtimeStats>) -> bool {
    stats.is_some_and(|s| {
        s.is_game_active && hardware::api_detect::is_render_mode(s.graphics_api.as_deref())
    })
}

/// 检测到受支持的渲染模式时，把 OSD 固定贴靠到目标窗口客户区顶部中间。
///
/// 参数：`config` 为即将发送给浮层的配置；`stats` 为当前采样快照。
/// 注意：只在游戏场景且渲染模式明确命中时覆盖用户选择的其他边角位置；
/// 桌面场景继续遵循设置中的位置。
fn dock_into_window_top(config: &mut osd::OverlayConfig, stats: Option<&RealtimeStats>) {
    if render_mode_detected(stats) {
        config.position = osd::OverlayPosition::TopCenter;
    }
}

/// 构造要提交给 OSD 线程的帧；不可见的浮层不付任何文本排版成本。
///
/// 参数：`config` 为本次更新配置；`settings` 为生效设置；`stats` 为已通过新鲜度
/// 检查的样本；`now_ms` 为当前时间。`config.enabled` 为假时直接返回空帧，
/// 让 OSD 线程走隐藏路径，避免每秒为不可见 OSD 分配并格式化全部监控项。
fn osd_frame_for(
    config: &osd::OverlayConfig,
    settings: &MonitorSettings,
    stats: Option<&RealtimeStats>,
    now_ms: i64,
) -> osd::OsdFrame {
    if !config.enabled {
        return osd::OsdFrame::default();
    }
    stats
        .map(|value| presentation::osd_frame(value, settings, now_ms))
        .unwrap_or_default()
}

/// 窗口可见且仍展示实时数据，或 OSD 开关打开时才需要硬件采样。
///
/// 关于页不显示实时数据；仅在「关于」页且 OSD 关闭时暂停采样，
/// 用户切回硬件/监控页的下一个 250ms tick 会立即唤醒采样线程。
fn sample_demand(visible: bool, page: i32, osd_requested: bool) -> bool {
    (visible && page <= 1) || osd_requested
}

/// 计算一次 250ms UI 刷新要显示的样本、过期提示以及是否清空过期 OSD。
///
/// 参数：`latest` 为采样线程发布的最近样本；`settings` 为生效设置；
/// `failure` 为采集线程失败原因；`now_ms` 为当前时间；`monitor_page` 为监控页是否可见；
/// `osd_visible` 与 `config`/`clear_osd` 分别为 OSD 可见性查询、配置生成与清空动作。
/// 返回：需要同步给界面的样本（仅监控页可见时）与过期提示文案。
/// 注意：`latest` 的快照必须在调用 `config`/`clear_osd` 前复制并释放锁；
/// 这些回调可以再次读取同一把锁，不能要求调用方在外层继续持有它。
#[allow(clippy::too_many_arguments)] // 闭包注入点独立可测，拆成结构体只会增加样板。
fn plan_sample_tick(
        latest: &Mutex<Option<RealtimeStats>>,
        settings: &MonitorSettings,
        failure: Option<&str>,
        now_ms: i64,
        monitor_page: bool,
        osd_visible: impl FnOnce() -> bool,
        config: impl FnOnce(Option<&RealtimeStats>) -> osd::OverlayConfig,
        clear_osd: impl FnOnce(osd::OverlayConfig),
    ) -> (Option<RealtimeStats>, Option<String>) {
        let osd_visible = osd_visible();
        let (snapshot, message) = {
            let guard = latest.lock().unwrap_or_else(|p| p.into_inner());
            let fresh = guard.as_ref().map(|stats| {
                presentation::snapshot_is_fresh(stats, settings.refresh_interval, now_ms)
            });
            let message = stale_message(fresh, failure).map(str::to_owned);
            // 仅硬件页或实际要清理可见 OSD 时才复制快照；隐藏后台暂停采样时零克隆。
            let keep = monitor_page || (message.is_some() && osd_visible);
            (keep.then(|| guard.clone()).flatten(), message)
        };
        if message.is_some() && osd_visible {
            clear_osd(config(snapshot.as_ref()));
        }
        let stats = if monitor_page { snapshot } else { None };
        (stats, message)
    }

struct Editor {
    store: Arc<Mutex<settings::SettingsStore>>,
    active: Arc<Mutex<MonitorSettings>>,
    draft: Rc<RefCell<MonitorSettings>>,
    latest: Arc<Mutex<Option<RealtimeStats>>>,
    dirty: Cell<bool>,
    force_osd: Arc<AtomicBool>,
    sender: osd::OverlaySender,
    wake: Arc<(Mutex<bool>, Condvar)>,
    timer: Rc<slint::Timer>,
    /// `--osd-anchor-pid` 指定的诊断窗口；`None` 表示跟随真实游戏进程。
    forced_anchor: Option<u32>,
}
impl Editor {
    /// 由当前设置与给定样本合成一份 OSD 配置。
    ///
    /// 参数：`s` 为要采用的监控设置；`stats` 为调用方已经取得的样本快照。
    /// 返回：含启用状态、贴靠锚点与样式的 `OverlayConfig`。
    /// 注意：`--show-osd` 只是临时强制开启，不写回配置；本函数不获取 `latest` 锁，
    /// 允许调用方在同一作用域内使用已读取的样本，避免同线程重复加锁死锁。
    fn config(&self, s: &MonitorSettings, stats: Option<&RealtimeStats>) -> osd::OverlayConfig {
        let mut c = presentation::overlay_config(s);
        let forced = self.force_osd.load(Ordering::Acquire) || self.forced_anchor.is_some();
        c.enabled = osd_enabled_for(stats, c.enabled, forced, s.osd_scope);
        c.anchor = anchor_for(stats, self.forced_anchor);
        // 游戏贴齐游戏窗口顶部；非游戏锚定整屏，紧贴屏幕顶部居中。
        c.docked = true;
        dock_into_window_top(&mut c, stats);
        force_top_center_for_non_game(&mut c, stats);
        c
    }
    /// 把草稿设置与最新样本同步到界面控件。
    ///
    /// 参数：`ui` 为主窗口。
    /// 注意：会重建传感器列表模型，拖拽进行中不应调用（会打断正被按住的芯片）。
    fn sync(&self, ui: &MainWindow) {
        let stats = self
            .latest
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone();
        let draft = self.draft.borrow().clone();
        ui_bridge::sync_settings(ui, &draft, stats.as_ref());
    }
    /// 发布当前生效设置，并按新配置刷新一帧 OSD。
    ///
    /// 参数：`replacement` 为 `Some` 时替换生效设置，`None` 表示只重放当前设置。
    /// 返回：OSD 更新失败时返回错误文本。
    /// 注意：持有发布锁期间不得调用任何界面属性设置器，避免锁序反转。
    fn publish(&self, replacement: Option<MonitorSettings>) -> Result<(), String> {
        publish_settings(&self.active, replacement, |current| {
            let stats = self
                .latest
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .clone();
            let now = chrono::Utc::now().timestamp_millis();
            let config = self.config(current, stats.as_ref());
            let fresh = stats
                .as_ref()
                .filter(|v| presentation::snapshot_is_fresh(v, current.refresh_interval, now));
            let frame = osd_frame_for(&config, current, fresh, now);
            self.sender.update(frame, config)
        })
    }
    /// 把草稿提交到磁盘并发布。
    ///
    /// 参数：`ui` 为主窗口（失败时用于显示错误）。
    /// 返回：保存并发布成功为 `true`；失败时 `false`，且草稿保持不变。
    /// 副作用：停止延迟提交计时器、写配置文件、唤醒采集线程。
    fn commit(&self, ui: &MainWindow) -> bool {
        self.timer.stop();
        let candidate = self.draft.borrow().clone();
        let result = self
            .store
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .commit(candidate.clone());
        match result {
            Ok(()) => {
                self.dirty.set(false);
                let update = self.publish(Some(candidate));
                let global = ui.global::<MonitorData>();
                global.set_save_error(
                    update
                        .err()
                        .map(|e| format!("设置已保存，但窗口切换失败：{e}"))
                        .unwrap_or_default()
                        .into(),
                );
                self.wake.1.notify_all();
                true
            }
            Err(error) => {
                ui.global::<MonitorData>()
                    .set_save_error(format!("保存失败：{error}").into());
                false
            }
        }
    }
    /// 有未保存改动时先提交，否则直接视为成功。
    ///
    /// 参数：`ui` 为主窗口。
    /// 返回：无需保存或保存成功为 `true`。
    fn flush(&self, ui: &MainWindow) -> bool {
        !self.dirty.get() || self.commit(ui)
    }

    /// 从磁盘重新读取设置并刷新界面。
    ///
    /// 参数：`ui` 为主窗口。
    /// 副作用：覆盖内存中的存储与草稿，并重新发布 OSD 配置。
    /// 注意：读取前会先 `flush`；若存在未保存改动且保存失败，则整体放弃重载。
    fn reload(&self, ui: &MainWindow) {
        if !self.flush(ui) {
            return;
        }
        let path = self
            .store
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .path
            .clone();
        let Some(parent) = path.parent() else {
            return;
        };
        let (loaded, warning) = settings::SettingsStore::open(parent);
        if let Some(error) = warning {
            ui.global::<MonitorData>().set_save_error(error.into());
            return;
        }
        let candidate = loaded.current.clone();
        *self.store.lock().unwrap_or_else(|p| p.into_inner()) = loaded;
        let update = self.publish(Some(candidate.clone()));
        *self.draft.borrow_mut() = candidate;
        self.sync(ui);
        ui.global::<MonitorData>()
            .set_save_error(update.err().unwrap_or_default().into());
        self.wake.1.notify_all();
    }
    /// 应用一次设置改动，并按需立即提交或延迟提交。
    ///
    /// 参数：`ui` 为主窗口；`next` 为变更结果（`Err` 时把错误显示到界面）；
    /// `immediate` 为真时立即提交（用于开关类操作），否则 250ms 后合并提交（滑杆/拖拽）。
    /// 注意：立即提交失败时只回滚本次改动，之前未保存的改动与错误信息保留供重试。
    fn edit(
        self: &Rc<Self>,
        ui: &MainWindow,
        next: Result<MonitorSettings, String>,
        immediate: bool,
    ) {
        match next {
            Ok(next) => {
                let before = DraftCheckpoint::apply(&self.draft, &self.dirty, next);
                self.sync(ui);
                if immediate {
                    if !before.finish(self.commit(ui), &self.draft, &self.dirty) {
                        // Revert only this attempted operation. Keep previous pending
                        // changes and the commit error available for an explicit retry.
                        self.sync(ui);
                    }
                } else {
                    let edit = self.clone();
                    let weak = ui.as_weak();
                    let delay = 250;
                    self.timer.start(
                        slint::TimerMode::SingleShot,
                        Duration::from_millis(delay),
                        move || {
                            if let Some(ui) = weak.upgrade() {
                                edit.commit(&ui);
                            }
                        },
                    );
                }
            }
            Err(error) => ui.global::<MonitorData>().set_save_error(error.into()),
        }
    }
}
/// 按 `--trace` 参数创建跟踪文件。
///
/// 参数：`path` 为 `None` 时不跟踪；否则必须是绝对路径。
/// 返回：`Ok(None)` 表示不跟踪；`Ok(Some(File))` 为已创建的文件。
/// 副作用：会创建父目录，并以 `create_new` 方式新建文件（已存在则报错，不覆盖旧记录）。
fn trace_file(path: Option<std::path::PathBuf>) -> Result<Option<File>, String> {
    path.map(|path| {
        if !path.is_absolute() {
            return Err("--trace 必须是绝对路径".into());
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(path)
            .map_err(|e| e.to_string())
    })
    .transpose()
}

/// 向跟踪文件追加一行 JSON 并立即 flush。
///
/// 参数：`file` 为跟踪文件（`None` 时静默跳过），`value` 按需构造要记录的事件。
/// 返回：序列化或写入失败时返回错误文本。
/// 注意：每行一条记录且强制 flush，保证进程崩溃时已写内容仍可读。
fn record(file: &mut Option<File>, value: impl FnOnce() -> serde_json::Value) -> Result<(), String> {
    if let Some(file) = file {
        serde_json::to_writer(&mut *file, &value()).map_err(|e| e.to_string())?;
        file.write_all(b"\n")
            .and_then(|_| file.flush())
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

// 默认窗口尺寸以 1120×700 为基准，随可用工作区等比放大或缩小，
// 同时限制在 960×600 到 1600×1000 之间，避免小屏溢出、大屏过小或带鱼屏
// 被横向拉得过宽。逻辑尺寸按工作区（扣除任务栏）的实际尺寸计算。
const WINDOW_WIDTH_RATIO: f32 = 0.737;
const WINDOW_HEIGHT_RATIO: f32 = 0.875;
const WINDOW_MIN_WIDTH: f32 = 960.0;
const WINDOW_MIN_HEIGHT: f32 = 600.0;
const WINDOW_MAX_WIDTH: f32 = 1600.0;
const WINDOW_MAX_HEIGHT: f32 = 1000.0;

/// 根据工作区逻辑尺寸计算默认窗口逻辑尺寸。
/// 适用 1K/2K/4K、16:10 与带鱼屏：按比例缩放但保留最大/最小舒适范围。
fn adaptive_window_size(usable_w: f32, usable_h: f32) -> (f32, f32) {
    let clamp_dimension = |value: f32, min: f32, max: f32, available: f32| -> f32 {
        let lower = min.min(available);
        let upper = max.min(available).max(lower);
        value.clamp(lower, upper)
    };
    (
        clamp_dimension(
            usable_w * WINDOW_WIDTH_RATIO,
            WINDOW_MIN_WIDTH,
            WINDOW_MAX_WIDTH,
            usable_w,
        ),
        clamp_dimension(
            usable_h * WINDOW_HEIGHT_RATIO,
            WINDOW_MIN_HEIGHT,
            WINDOW_MAX_HEIGHT,
            usable_h,
        ),
    )
}

/// 根据工作区物理矩形与 DPI 缩放计算窗口的物理尺寸及居中位置。
/// 左右与上下留白严格相等：必要时把宽/高各减 1 像素以匹配工作区奇偶性。
fn fit_window_layout(
    work_area: (i32, i32, i32, i32),
    scale: f32,
) -> Option<((u32, u32), (i32, i32))> {
    if !scale.is_finite() || scale <= 0.0 {
        return None;
    }
    let (wx, wy, ww, wh) = work_area;
    if ww <= 0 || wh <= 0 {
        return None;
    }
    // 四周保留 8px 缓冲，换算为逻辑像素后再计算窗口大小。
    let usable_w = ww as f32 / scale - 16.0;
    let usable_h = wh as f32 / scale - 16.0;
    if usable_w <= 0.0 || usable_h <= 0.0 {
        return None;
    }
    let (logical_w, logical_h) = adaptive_window_size(usable_w, usable_h);
    let mut pw = ((logical_w * scale).round() as i32).clamp(1, ww);
    let mut ph = ((logical_h * scale).round() as i32).clamp(1, wh);
    if (ww - pw) % 2 != 0 && pw > 1 {
        pw -= 1;
    }
    if (wh - ph) % 2 != 0 && ph > 1 {
        ph -= 1;
    }
    let x = wx + (ww - pw) / 2;
    let y = wy + (wh - ph) / 2;
    Some(((pw as u32, ph as u32), (x, y)))
}

/// 启动主界面与采集线程，运行事件循环直到退出。
///
/// 参数：`options` 为已解析的命令行选项（配置目录、资源根、跟踪文件等）。
/// 返回：正常退出返回 `Ok`；任一环节失败返回中文错误文本（取首个失败原因）。
/// 副作用：创建窗口与托盘、启动采集线程与 OSD 浮层、写配置与跟踪文件。
/// 注意：退出前必须依次完成“保存设置 → 停止采集 → 关闭 OSD”，任何一步失败都会
/// 通过返回值上报，不会被静默吞掉。
pub(super) fn run(options: Options) -> Result<(), String> {
    let resources = options.resources()?;
    let state_dir = options.state()?;
    let (store, warning) = settings::SettingsStore::open(&state_dir);
    let initial = store.current.clone();
    let force_osd = Arc::new(AtomicBool::new(options.show_osd));
    let forced_anchor = options.osd_anchor_pid;
    let active = Arc::new(Mutex::new(initial.clone()));
    let latest = Arc::new(Mutex::new(None::<RealtimeStats>));
    let sampler_failure = Arc::new(Mutex::new(None::<String>));
    let overview_state = Arc::new(Mutex::new(None::<HardwareOverview>));
    let signal = Arc::new((Mutex::new(false), Condvar::new()));
    let refresh = Arc::new(AtomicBool::new(false));
    let trace_path = options.trace.clone();
    let mut trace = trace_file(options.trace)?;
    record(&mut trace, || {
        json!(launch_paths::capture(trace_path.as_deref(), &resources, &state_dir)
            .expect("an opened trace has a requested path"))
    })?;
    let game_capture = !options.hardware_only;
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .select()
        .map_err(|e| e.to_string())?;
    let ui = MainWindow::new().map_err(|e| e.to_string())?;
    // 版本号只有真实来源：Cargo 包版本（与 assets/app.rc 的资源版本同步维护）。
    ui.global::<AppData>()
        .set_about_version(concat!("v", env!("CARGO_PKG_VERSION")).into());
    ui.global::<AppData>()
        .set_about_version_number(env!("CARGO_PKG_VERSION").into());
    // Ask the OS once, before any page binds a font family, so the Slint UI and
    // the Win32 OSD render the same face the user has configured.
    ui.global::<Theme>()
        .set_ui_font(native_ui::system_ui_font_family().into());
    let theme_store = Rc::new(RefCell::new(native_ui::ThemeStore::open(&state_dir)));
    ui.global::<Theme>()
        .set_dark(theme_store.borrow().actual_dark());
    ui.global::<AppData>()
        .set_theme_mode(theme_store.borrow().mode);
    let overlay = Rc::new(RefCell::new(osd::NativeOverlay::new()?));
    let editor = Rc::new(Editor {
        dirty: Cell::new(false),
        force_osd: force_osd.clone(),
        store: Arc::new(Mutex::new(store)),
        active: active.clone(),
        draft: Rc::new(RefCell::new(initial)),
        latest: latest.clone(),
        sender: overlay.borrow().sender(),
        wake: signal.clone(),
        timer: Rc::new(slint::Timer::default()),
        forced_anchor: options.osd_anchor_pid,
    });
    editor.sync(&ui);
    if let Some(warning) = warning {
        ui.global::<MonitorData>().set_save_error(warning.into());
    }

    let weak = ui.as_weak();
    let edit = editor.clone();
    ui.global::<MonitorData>().on_change(move |field, value| {
        if let Some(ui) = weak.upgrade() {
            if field.as_str() == "enabled" {
                edit.force_osd.store(false, Ordering::Release);
            }
            let next = ui_bridge::mutate(&edit.draft.borrow(), field.as_str(), value);
            edit.edit(&ui, next, field.as_str() == "enabled");
        }
    });
    let weak = ui.as_weak();
    let edit = editor.clone();
    ui.global::<MonitorData>().on_toggle_item(move |key| {
        if let Some(ui) = weak.upgrade() {
            let next = ui_bridge::toggle(&edit.draft.borrow(), key.as_str());
            edit.edit(&ui, next, true);
        }
    });
    let weak = ui.as_weak();
    let edit = editor.clone();
    ui.global::<MonitorData>().on_drag_item(move |key, index| {
        if let Some(ui) = weak.upgrade() {
            // Slint 报的是「可见芯片里的第几格」，reorder 要的是完整 item_order 的位置。
            // 两者之间隔着不显示的展开子项（如 fg_type），必须换算，否则每跨过
            // 一个隐形项就少走一格——实测一次拖 3 格只移动 2 格。
            let order_index = ui_bridge::visible_index_to_order(&edit.draft.borrow(), index);
            let next = ui_bridge::reorder(&edit.draft.borrow(), key.as_str(), order_index);
            if std::env::var("NANOSTAT_DRAG_TRACE").is_ok() {
                eprintln!(
                    "[drag-item] key={:?} visible={} order={} changed={}",
                    key.as_str(),
                    index,
                    order_index,
                    next.item_order != edit.draft.borrow().item_order
                );
            }
            // 指针仍停在同一格时 reorder 会原样返回：此时顺序没有变，不能走 edit()。
            // edit() 里无条件 sync(ui)，而 sync_settings 每次都 set_sensors(list(..))，
            // 也就是每次都换一个全新的 VecModel——Slint 会据此销毁并重建整排芯片，
            // 正被按住的 TouchArea 随之复位。拖到格子边上轻微回弹就会落到这里，
            // 表现为"松手弹回原位/拖到一半跳掉"。顺序没变就不该碰模型。
            if next.item_order == edit.draft.borrow().item_order {
                return;
            }
            edit.edit(&ui, Ok(next), false);
        }
    });
    let weak = ui.as_weak();
    let edit = editor.clone();
    ui.global::<MonitorData>().on_drag_committed(move || {
        // 松手即落定：拖动中的 drag-item 走 250ms 延迟提交，用户拖完立刻切页/关窗
        // 会让最后一格停留在内存 draft 里，界面下次重建就"弹回原位"。
        if let Some(ui) = weak.upgrade() {
            edit.commit(&ui);
        }
    });
    let weak = ui.as_weak();
    let edit = editor.clone();
    ui.global::<MonitorData>().on_refresh_settings(move || {
        if let Some(ui) = weak.upgrade() {
            edit.reload(&ui);
        }
    });
    let weak = ui.as_weak();
    let themes = theme_store.clone();
    ui.global::<AppData>().on_theme(move |mode| {
        if let Some(ui) = weak.upgrade() {
            let result = themes.borrow_mut().change(mode);
            ui.global::<AppData>().set_theme_mode(themes.borrow().mode);
            ui.global::<Theme>().set_dark(themes.borrow().actual_dark());
            ui.global::<AppData>()
                .set_theme_error(result.err().unwrap_or_default().into());
        }
    });
    let weak = ui.as_weak();
    let reload = refresh.clone();
    let wake = signal.clone();
    ui.global::<AppData>().on_refresh(move || {
        if let Some(ui) = weak.upgrade() {
            ui.global::<AppData>().set_loading(true);
            reload.store(true, Ordering::Release);
            wake.1.notify_all();
        }
    });
    let weak = ui.as_weak();
    let info = overview_state.clone();
    ui.global::<AppData>().on_copy_info(move || {
        if let Some(ui) = weak.upgrade() {
            if let Some(info) = info.lock().unwrap_or_else(|p| p.into_inner()).as_ref() {
                match native_ui::copy_text(&ui_bridge::hardware_text(info)) {
                    Ok(()) => {
                        ui.global::<AppData>().set_copied(true);
                        let w = ui.as_weak();
                        slint::Timer::single_shot(Duration::from_secs(2), move || {
                            if let Some(ui) = w.upgrade() {
                                ui.global::<AppData>().set_copied(false);
                            }
                        });
                    }
                    Err(e) => ui.global::<AppData>().set_error(e.into()),
                }
            }
        }
    });
    let weak = ui.as_weak();
    ui.global::<AppData>().on_open_link(move |url| {
        if let Some(ui) = weak.upgrade() {
            if let Err(e) = native_ui::open_link(url.as_str()) {
                ui.global::<AppData>().set_error(e.into());
            }
        }
    });
    let weak = ui.as_weak();
    let edit = editor.clone();
    ui.on_window_action(move |action| {
        if let Some(ui) = weak.upgrade() {
            match action.as_str() {
                "minimize" => ui.window().set_minimized(true),
                "maximize" => {
                    let m = !ui.window().is_maximized();
                    ui.window().set_maximized(m);
                    ui.set_window_maximized(m);
                }
                "hide"
                    // 保存失败时窗口保持打开：错误文字显示在监控页的 save-error 上。
                    if edit.flush(&ui) => {
                        let _ = ui.hide();
                    }
                _ => {}
            }
        }
    });
    // Match the original close-to-tray behavior, with a real native tray recovery path.
    let weak = ui.as_weak();
    let edit = editor.clone();
    ui.window().on_close_requested(move || {
        if let Some(ui) = weak.upgrade() {
            if !edit.flush(&ui) {
                return slint::CloseRequestResponse::KeepWindowShown;
            }
        }
        slint::CloseRequestResponse::HideWindow
    });
    // F1 and the tray "关于" entry navigate the main window to the About page
    // instead of opening a second window.
    let weak = ui.as_weak();
    ui.on_show_about(move || {
        if let Some(ui) = weak.upgrade() {
            ui.set_page(2);
            ui.window().set_minimized(false);
            let _ = ui.show();
        }
    });
    let tray = NativeTray::new().map_err(|e| e.to_string())?;
    let weak = ui.as_weak();
    tray.on_show_main(move || {
        if let Some(ui) = weak.upgrade() {
            ui.window().set_minimized(false);
            let _ = ui.show();
        }
    });
    let weak = ui.as_weak();
    let edit = editor.clone();
    tray.on_exit_app(move || {
        if let Some(ui) = weak.upgrade() {
            request_exit(
                || edit.flush(&ui),
                || {
                    ui.window().set_minimized(false);
                    let _ = ui.show();
                },
                || {
                    let _ = slint::quit_event_loop();
                },
            );
        } else {
            let _ = slint::quit_event_loop();
        }
    });
    let weak = ui.as_weak();
    tray.on_show_about(move || {
        if let Some(ui) = weak.upgrade() {
            ui.set_page(2);
            ui.window().set_minimized(false);
            let _ = ui.show();
        }
    });

    let weak = ui.as_weak();
    let run_settings = active.clone();
    let samples = latest.clone();
    let signal_worker = signal.clone();
    let info_cache = overview_state.clone();
    let reload = refresh.clone();
    let sender = editor.sender.clone();
    let runtime_osd = force_osd.clone();
    let runtime_ui = force_osd.clone();
    let failure_worker = sampler_failure.clone();
    let sampling_demand = Arc::new(AtomicBool::new(true));
    let demand_worker = sampling_demand.clone();
    let worker = std::thread::Builder::new().name("native-hardware-sampler".into()).spawn(move || -> Result<(), String> {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<(), String> {
            let info = collector::start(&resources, game_capture);
            record(&mut trace, || json!({"event":"collector-start","pid":std::process::id(),"elevated":info.elevated,"bridge_started":info.bridge_available,"presentmon_configured":info.presentmon_configured,"notices":info.notices}))?;
            let overview = hardware::get_hardware_overview();
            let mut gpu_available = overview.gpu.is_some();
            *info_cache.lock().unwrap_or_else(|p| p.into_inner()) = Some(overview.clone());
            weak.upgrade_in_event_loop(move |ui| ui_bridge::overview(&ui, &overview)).map_err(|e| e.to_string())?;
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
                    let _ = weak.upgrade_in_event_loop(move |ui| ui_bridge::overview(&ui, &overview));
                }
                // Hardware I/O is outside the gate; acquire the current settings
                // only after collection and hold them through the actual update.
                let stats = hardware::get_realtime_stats();
                let (update, interval) = publish_settings(&run_settings, None, |settings| {
                    *samples.lock().unwrap_or_else(|p| p.into_inner()) = Some(stats.clone());
                    let mut config = presentation::overlay_config(settings);
                    config.enabled = osd_enabled_for(
                        Some(&stats),
                        config.enabled,
                        runtime_osd.load(Ordering::Acquire) || forced_anchor.is_some(),
                        settings.osd_scope,
                    );
                    // 每个采样周期重新取一次游戏窗口位置：窗口被拖动/缩放时面板能跟上。
                    config.anchor = anchor_for(Some(&stats), forced_anchor);
                    config.docked = true;
                    dock_into_window_top(&mut config, Some(&stats));
                    force_top_center_for_non_game(&mut config, Some(&stats));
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
                    let _ = weak.upgrade_in_event_loop(move |ui| ui.global::<MonitorData>().set_save_error(format!("窗口更新失败：{e}").into()));
                }
                for (h, v) in history.iter_mut().zip([stats.cpu_usage, stats.gpu_usage]) {
                    if v.is_finite() && (0.0..=100.0).contains(&v) {
                        if h.len() >= 60 { h.pop_front(); }
                        h.push_back(v);
                    }
                }
                let h = std::array::from_fn(|i| history[i].iter().copied().collect::<Vec<_>>());
                record(&mut trace, || json!({"event":"sample","stats":&stats}))?;
                if weak.upgrade_in_event_loop(move |ui| ui_bridge::readings(&ui, &stats, h, gpu_available)).is_err() { break; }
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
                publish_settings(&run_settings, None, |settings| {
                    *samples.lock().unwrap_or_else(|p| p.into_inner()) = None;
                    let mut config = presentation::overlay_config(settings);
                    config.enabled = false;
                    let _ = sender.update(osd::OsdFrame::default(), config);
                });
            },
            |error| {
                let error = error.to_owned();
                let _ = weak.upgrade_in_event_loop(move |ui| {
                    ui_bridge::clear_stale(&ui, &error);
                    ui.global::<AppData>().set_loading(false);
                });
            },
            collector::shutdown,
        );
        let _ = record(&mut trace, || json!({"event":"collector-stop","result":result.as_ref().err(),"cleanup_error":cleanup.as_ref().err()}));
        result.and(cleanup)
    }).map_err(|e| e.to_string())?;
    let timer = slint::Timer::default();
    let weak = ui.as_weak();
    let themes = theme_store.clone();
    let osd_owner = overlay.clone();
    let editing = editor.clone();
    let failure_ui = sampler_failure.clone();
    let demand_ui = sampling_demand.clone();
    let last_demand = Cell::new(true);
    let date_minute = Cell::new(i64::MIN);
    let theme_ticks = Cell::new(0u8);
    let last_preview_ts = Cell::new(i64::MIN);
    let was_monitor_visible = Cell::new(false);
    let was_hardware_visible = Cell::new(false);
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(250),
        move || {
            if let Some(ui) = weak.upgrade() {
                let visible = ui.window().is_visible() && !ui.window().is_minimized();
                let page = ui.get_page();
                let osd_requested = runtime_ui.load(Ordering::Acquire)
                    || editing
                        .active
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .enabled;
                let demand_now = sample_demand(visible, page, osd_requested);
                if last_demand.get() != demand_now {
                    last_demand.set(demand_now);
                    demand_ui.store(demand_now, Ordering::Release);
                    if demand_now {
                        editing.wake.1.notify_all();
                    }
                }
                if visible {
                    let maximized = ui.window().is_maximized();
                    if ui.get_window_maximized() != maximized {
                        ui.set_window_maximized(maximized);
                    }
                    let now = chrono::Local::now();
                    let minute = now.timestamp() / 60;
                    if date_minute.get() != minute {
                        date_minute.set(minute);
                        ui.global::<AppData>()
                            .set_date_time(now.format("%Y/%m/%d %H:%M").to_string().into());
                    }
                    if themes.borrow().mode == 2 {
                        // 跟随系统主题只每 4 个 tick（1 秒）查一次注册表。
                        let next = theme_ticks.get().wrapping_add(1);
                        if next >= 4 {
                            theme_ticks.set(0);
                            ui.global::<Theme>().set_dark(themes.borrow().actual_dark());
                        } else {
                            theme_ticks.set(next);
                        }
                    }
                }
                let monitor_page = visible && page == 1;
                let failure = failure_ui.lock().unwrap_or_else(|p| p.into_inner()).clone();
                let (stats, message) = publish_settings(&editing.active, None, |settings| {
                    plan_sample_tick(
                        &editing.latest,
                        settings,
                        failure.as_deref(),
                        chrono::Utc::now().timestamp_millis(),
                        monitor_page,
                        || osd_owner.borrow().diagnostics().visible,
                        |stats| editing.config(settings, stats),
                        |config| {
                            let _ = editing
                                .sender
                                .update(osd::OsdFrame::default(), config);
                        },
                    )
                });
                // UI work is deliberately outside both publication/cache locks.
                if visible {
                    if let Some(message) = message {
                        ui_bridge::clear_stale(&ui, &message);
                        ui.global::<AppData>().set_loading(false);
                    }
                    if monitor_page {
                        // 预览模型每次重建都会触发 Slint 重新排版；只在进入监控页
                        // 或样本时间戳变化时同步（用户改设置时由 edit.sync 立即刷新）。
                        let ts = stats.as_ref().map(|s| s.timestamp).unwrap_or(i64::MIN);
                        if !was_monitor_visible.get() || ts != last_preview_ts.get() {
                            was_monitor_visible.set(true);
                            last_preview_ts.set(ts);
                            let current = editing.draft.borrow().clone();
                            ui_bridge::sync_preview(&ui, &current, stats.as_ref());
                        }
                    } else {
                        was_monitor_visible.set(false);
                    }
                    if page == 0 && !was_hardware_visible.get() {
                        // 切回/恢复硬件页时立刻唤醒采样线程，避免先显示旧数值一秒。
                        editing.wake.1.notify_all();
                    }
                    was_hardware_visible.set(page == 0);
                } else {
                    was_monitor_visible.set(false);
                    was_hardware_visible.set(false);
                }
            }
        },
    );
    if let Some(seconds) = options.auto_close {
        slint::Timer::single_shot(Duration::from_secs(seconds), || {
            let _ = slint::quit_event_loop();
        });
    }
    // Fit the window to this screen before showing it.
    //
    // Size against the real work area (excluding the taskbar), scaling for
    // 1K/2K/4K, 16:10 and ultrawide screens. The target window stays within a
    // comfortable min/max range and is centred later with equal margins on
    // opposite sides.
    let fit = {
        let weak = ui.as_weak();
        move || {
            let Some(ui) = weak.upgrade() else { return };
            let Some((wx, wy, area_w, area_h)) = native_ui::primary_work_area() else { return };
            let scale = ui.window().scale_factor();
            if let Some(((pw, ph), _)) = fit_window_layout((wx, wy, area_w, area_h), scale) {
                ui.window().set_size(slint::WindowSize::Physical(slint::PhysicalSize::new(
                    pw, ph,
                )));
            }
        }
    };
    // Open centred in the primary work area so left/right and top/bottom
    // margins are symmetrical and the window never covers the taskbar.
    //
    // `show()` returns before the backend has laid the window out, so `size()`
    // still reports the minimum size at that moment and centring on it lands the
    // window off-centre. Centre after the resize has been applied.
    let centre = {
        let weak = ui.as_weak();
        move || {
            let Some(ui) = weak.upgrade() else { return };
            let Some((mx, my, mw, mh)) = native_ui::primary_work_area()
                .or_else(native_ui::primary_monitor_rect)
            else {
                return;
            };
            let size = ui.window().size();
            if size.width == 0 || size.height == 0 {
                return;
            }
            let x = mx + (mw - size.width as i32) / 2;
            let y = my + (mh - size.height as i32) / 2;
            ui.window().set_position(slint::WindowPosition::Physical(
                slint::PhysicalPosition::new(x.max(mx), y.max(my)),
            ));
        }
    };
    let result = ui
        .show()
        .map(|()| {
            fit();
            slint::Timer::single_shot(Duration::from_millis(120), centre);
        })
        .map_err(|e| e.to_string())
        .and_then(|_| slint::run_event_loop_until_quit().map_err(|e| e.to_string()));
    timer.stop();
    let final_save = if editor.flush(&ui) {
        Ok(())
    } else {
        Err(ui.global::<MonitorData>().get_save_error().to_string())
    };
    editor.timer.stop();
    *signal.0.lock().unwrap_or_else(|p| p.into_inner()) = true;
    signal.1.notify_all();
    let _ = ui.hide();
    drop(tray);
    let worker_result = worker
        .join()
        .map_err(|_| "采集线程 join 失败".to_string())
        .and_then(|r| r);
    let osd_result = overlay.borrow_mut().shutdown();
    result.and(final_save).and(worker_result).and(osd_result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{mpsc, TryLockError};

    #[test]
    fn absent_trace_does_not_construct_launch_path_observations() {
        let mut trace = trace_file(None).unwrap();
        record(&mut trace, || {
            panic!("without a trace, no launch-path query or event construction may run")
        })
        .unwrap();
        assert!(trace.is_none());
    }

    // Pure in-memory fixtures: these tests start no GUI/collector and create no files.
    fn configuration(enabled: bool) -> MonitorSettings {
        MonitorSettings {
            enabled,
            ..Default::default()
        }
    }

    #[test]
    fn disabled_or_about_page_skips_consumer_work_without_hiding_osd_demand() {
        assert!(sample_demand(true, 0, false));
        assert!(sample_demand(true, 1, false));
        assert!(!sample_demand(true, 2, false), "about page has no live readings");
        assert!(sample_demand(true, 2, true), "enabled OSD still needs samples");
        assert!(sample_demand(false, 0, true), "hidden window with OSD keeps sampling");
        assert!(!sample_demand(false, 0, false), "hidden idle window pauses sampling");
    }

    #[test]
    fn disabled_osd_never_materializes_text_for_hidden_overlay() {
        let stats = presentation::fixture_stats();
        let settings = configuration(false);
        let mut config = presentation::overlay_config(&settings);
        config.enabled = false;
        let hidden = osd_frame_for(&config, &settings, Some(&stats), 1_000);
        assert!(hidden.rows.is_empty(), "disabled OSD must submit an empty frame");

        config.enabled = true;
        let visible = osd_frame_for(&config, &settings, Some(&stats), 1_000);
        assert!(!visible.rows.is_empty(), "enabled OSD still materializes its frame");
    }

    #[test]
    /// 回归锁：生效设置的发布顺序必须与替换顺序一致，读方不得看到中间态。
    fn active_gate_holds_through_update_and_orders_replacement() {
        let active = Arc::new(Mutex::new(configuration(true)));
        let published = Arc::new(Mutex::new(Vec::new()));
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let sampling_active = active.clone();
        let sampling_sink = published.clone();
        let sampler = std::thread::spawn(move || {
            publish_settings(&sampling_active, None, |settings| {
                entered_tx.send(()).unwrap();
                release_rx.recv_timeout(Duration::from_secs(5)).unwrap();
                sampling_sink.lock().unwrap().push(settings.enabled);
            });
        });
        entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        let held_during_update = matches!(active.try_lock(), Err(TryLockError::WouldBlock));
        let (attempt_tx, attempt_rx) = mpsc::channel();
        let (done_tx, done_rx) = mpsc::channel();
        let commit_active = active.clone();
        let commit_sink = published.clone();
        let commit = std::thread::spawn(move || {
            attempt_tx.send(()).unwrap();
            publish_settings(&commit_active, Some(configuration(false)), |settings| {
                commit_sink.lock().unwrap().push(settings.enabled);
            });
            done_tx.send(()).unwrap();
        });
        attempt_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        let commit_waited = matches!(done_rx.try_recv(), Err(mpsc::TryRecvError::Empty));
        release_tx.send(()).unwrap();
        if commit_waited {
            done_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        }
        sampler.join().unwrap();
        commit.join().unwrap();
        assert!(
            held_during_update,
            "the publication callback must own active"
        );
        assert!(
            commit_waited,
            "replacement must not overtake an in-flight update"
        );
        assert_eq!(*published.lock().unwrap(), vec![true, false]);
        assert!(!active.lock().unwrap().enabled);
    }

    /// 延迟提交必须发布“提交时”的设置，而不是采样前的旧设置。
    #[test]
    fn delayed_sample_publishes_current_not_pre_collection_settings() {
        let active = Arc::new(Mutex::new(configuration(true)));
        let (collecting_tx, collecting_rx) = mpsc::channel();
        let (collected_tx, collected_rx) = mpsc::channel();
        let sampling_active = active.clone();
        let sampler = std::thread::spawn(move || {
            collecting_tx.send(()).unwrap();
            collected_rx.recv_timeout(Duration::from_secs(5)).unwrap();
            publish_settings(&sampling_active, None, |settings| settings.enabled)
        });
        collecting_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        let committed = publish_settings(&active, Some(configuration(false)), |settings| {
            settings.enabled
        });
        collected_tx.send(()).unwrap();
        assert!(!committed);
        assert!(
            !sampler.join().unwrap(),
            "collection finishing after disable must not re-enable OSD"
        );
    }
    /// 立即提交失败时，草稿与脏标记都要回滚到改动前状态。

    #[test]
    fn failed_immediate_edit_restores_previous_draft_and_dirty_state() {
        for was_dirty in [false, true] {
            let mut before = configuration(false);
            before.font_size = 18;
            before.item_rows.insert("gpu".into(), 2);
            let expected = serde_json::to_value(&before).unwrap();
            let draft = RefCell::new(before);
            let dirty = Cell::new(was_dirty);
            let next = ui_bridge::mutate(&draft.borrow(), "enabled", 1).unwrap();
            let checkpoint = DraftCheckpoint::apply(&draft, &dirty, next);
            assert!(draft.borrow().enabled);
            assert!(dirty.get());
            assert!(!checkpoint.finish(false, &draft, &dirty));
            assert_eq!(serde_json::to_value(&*draft.borrow()).unwrap(), expected);
            assert_eq!(dirty.get(), was_dirty);
        }
    }

    /// 立即提交成功时不得把草稿回滚成旧值。
    #[test]
    fn successful_immediate_edit_does_not_restore_old_draft() {
        let draft = RefCell::new(configuration(false));
        let dirty = Cell::new(false);
        let next = ui_bridge::mutate(&draft.borrow(), "enabled", 1).unwrap();
        let expected = serde_json::to_value(&next).unwrap();
        let checkpoint = DraftCheckpoint::apply(&draft, &dirty, next);
        dirty.set(false); // Editor::commit marks a successfully persisted candidate clean.
        assert!(checkpoint.finish(true, &draft, &dirty));
        assert_eq!(serde_json::to_value(&*draft.borrow()).unwrap(), expected);
        assert!(!dirty.get());
    }

    /// 托盘退出必须先保存；保存失败则恢复窗口而不是退出。
    #[test]
    fn tray_exit_flushes_first_and_recovers_instead_of_quitting_on_failure() {
        for (saved, expected) in [
            (false, vec!["flush", "recover"]),
            (true, vec!["flush", "quit"]),
        ] {
            let calls = RefCell::new(Vec::new());
            let exited = request_exit(
                || {
                    calls.borrow_mut().push("flush");
                    saved
                },
                || {
                    calls.borrow_mut().push("recover");
                },
                || {
                    calls.borrow_mut().push("quit");
                },
            );
            assert_eq!(exited, saved);
            assert_eq!(*calls.borrow(), expected);
        }
    }

    /// 采集失败时必须先清样本并通知界面，再执行可能阻塞的清理。
    #[test]
    fn sampler_failure_clears_and_notifies_before_blocking_cleanup() {
        let failure = Arc::new(Mutex::new(None));
        let events = Arc::new(Mutex::new(Vec::new()));
        let (cleanup_tx, cleanup_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let worker_failure = failure.clone();
        let worker_events = events.clone();
        let worker = std::thread::spawn(move || {
            retire_sampler(
                &worker_failure,
                Some("trace write failed"),
                || {
                    worker_events.lock().unwrap().push("clear");
                },
                |error| {
                    assert_eq!(error, "trace write failed");
                    worker_events.lock().unwrap().push("notify");
                },
                || {
                    cleanup_tx.send(()).unwrap();
                    release_rx.recv_timeout(Duration::from_secs(5)).unwrap();
                    worker_events.lock().unwrap().push("cleanup");
                    Err::<(), String>("cleanup failed".into())
                },
            )
        });
        cleanup_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(
            failure.lock().unwrap().as_deref(),
            Some("trace write failed")
        );
        assert_eq!(*events.lock().unwrap(), vec!["clear", "notify"]);
        release_tx.send(()).unwrap();
        assert_eq!(worker.join().unwrap(), Err("cleanup failed".to_string()));
        assert_eq!(*events.lock().unwrap(), vec!["clear", "notify", "cleanup"]);
    }

    /// 启动初期没有样本时界面保持安静，但采集失败仍要显示。
    #[test]
    fn timer_none_is_quiet_at_startup_but_keeps_sampler_failure() {
        assert_eq!(stale_message(None, None), None);
        assert_eq!(stale_message(Some(true), None), None);
        assert_eq!(
            stale_message(Some(false), None),
            Some("样本过期，等待采集恢复")
        );
        assert_eq!(
            stale_message(None, Some("trace write failed")),
            Some("trace write failed")
        );
        assert_eq!(
            stale_message(Some(true), Some("trace write failed")),
            Some("trace write failed")
        );
    }

    /// 非游戏软件与桌面都不锚定应用窗口，直接使用整块显示器并紧贴屏幕顶部居中；
    /// 只有检测到游戏窗口时才锚定游戏程序窗口。
    #[test]
    fn non_game_osd_uses_screen_top_center_without_window_anchor() {
        let mut stats = presentation::fixture_stats();
        stats.is_game_active = false;
        stats.desktop_active = false;
        assert_eq!(anchor_for(Some(&stats), None), None);
        // 桌面或托盘溢出等壳层浮窗在前台时同样直接贴屏幕顶部居中。
        stats.desktop_active = true;
        assert_eq!(anchor_for(Some(&stats), None), None);
        assert_eq!(anchor_for(None, None), None);
        let mut config = osd::OverlayConfig {
            position: osd::OverlayPosition::BottomLeft,
            ..Default::default()
        };
        force_top_center_for_non_game(&mut config, Some(&stats));
        assert_eq!(config.position, osd::OverlayPosition::TopCenter);
        // 游戏状态不改写位置设置，沿用游戏自身的位置逻辑。
        stats.desktop_active = false;
        stats.is_game_active = true;
        let mut game_config = osd::OverlayConfig {
            position: osd::OverlayPosition::BottomLeft,
            ..Default::default()
        };
        force_top_center_for_non_game(&mut game_config, Some(&stats));
        assert_eq!(game_config.position, osd::OverlayPosition::BottomLeft);
    }

    /// 显示范围按钮控制非游戏场景是否显示；诊断参数仍可强制显示。
    #[test]
    fn osd_visibility_follows_selected_scope_for_apps_and_desktop() {
        let mut stats = presentation::fixture_stats();
        stats.is_game_active = false;
        stats.desktop_active = false;
        // 普通软件/应用前台：仅「全部窗口」显示。
        assert!(!osd_enabled_for(Some(&stats), true, false, OsdScope::GameOnly));
        assert!(!osd_enabled_for(Some(&stats), true, false, OsdScope::GameAndDesktop));
        assert!(osd_enabled_for(Some(&stats), true, false, OsdScope::Always));
        assert!(!osd_enabled_for(Some(&stats), false, false, OsdScope::Always));
        assert!(osd_enabled_for(None, true, true, OsdScope::GameOnly));
        // 桌面：仅「仅游戏」隐藏。
        stats.desktop_active = true;
        assert!(!osd_enabled_for(Some(&stats), true, false, OsdScope::GameOnly));
        assert!(osd_enabled_for(Some(&stats), true, false, OsdScope::GameAndDesktop));
        assert!(osd_enabled_for(Some(&stats), true, false, OsdScope::Always));
        // 游戏：三种范围都显示。
        stats.desktop_active = false;
        stats.is_game_active = true;
        for scope in [OsdScope::GameOnly, OsdScope::GameAndDesktop, OsdScope::Always] {
            assert!(osd_enabled_for(Some(&stats), true, false, scope));
        }
    }

    /// 回归锁：样本过期且 OSD 可见时，清空 OSD 必须复用已复制的样本，
    /// 不能在仍持有 `latest` 锁时再次读取它（旧实现会令 UI 线程自锁死）。
    #[test]
    fn stale_osd_clear_releases_latest_lock_before_config_and_update() {
        let latest = Arc::new(Mutex::new(Some(presentation::fixture_stats())));
        latest.lock().unwrap().as_mut().unwrap().timestamp = 1_000;
        let settings = configuration(true);
        let (done_tx, done_rx) = mpsc::channel();
        let worker_latest = latest.clone();
        let worker = std::thread::spawn(move || {
            let cleared = std::cell::Cell::new(false);
            let (stats, message) = plan_sample_tick(
                &worker_latest,
                &settings,
                None,
                10_000,
                true,
                || true,
                |snapshot| {
                    // 与 Editor::config 一样再次加锁同一把 latest；若外层仍持锁会卡死这里。
                    let guard = worker_latest.lock().unwrap();
                    assert!(guard.is_some());
                    assert!(snapshot.is_some());
                    osd::OverlayConfig::default()
                },
                |_config| cleared.set(true),
            );
            done_tx
                .send((stats.is_some(), message, cleared.get()))
                .unwrap();
        });
        let result = done_rx
            .recv_timeout(Duration::from_secs(2))
            .expect("stale OSD path re-locked latest and deadlocked");
        worker.join().unwrap();
        assert_eq!(
            result,
            (
                true,
                Some("样本过期，等待采集恢复".to_string()),
                true
            )
        );
    }

    /// 隐藏且无可见 OSD 时，过期样本不应触发配置回调和整份快照复制。
    #[test]
    fn hidden_stale_tick_skips_config_when_osd_not_visible() {
        let latest = Arc::new(Mutex::new(Some(presentation::fixture_stats())));
        latest.lock().unwrap().as_mut().unwrap().timestamp = 1_000;
        let settings = configuration(true);
        let (stats, message) = plan_sample_tick(
            &latest,
            &settings,
            None,
            10_000,
            false,
            || false,
            |_| panic!("hidden OSD must not request config"),
            |_| panic!("hidden OSD must not be cleared"),
        );
        assert!(stats.is_none());
        assert_eq!(message.as_deref(), Some("样本过期，等待采集恢复"));
    }

    #[test]
    fn adaptive_window_size_keeps_comfortable_bounds() {
        let (w, h) = adaptive_window_size(1520.0, 800.0);
        assert!((w - 1120.24).abs() < 0.1);
        assert!((h - 700.0).abs() < 0.1);
        assert_eq!(adaptive_window_size(3424.0, 1384.0), (1600.0, 1000.0));
        assert_eq!(adaptive_window_size(800.0, 600.0), (800.0, 600.0));
        assert_eq!(adaptive_window_size(500.0, 400.0), (500.0, 400.0));
    }

    #[test]
    fn window_layout_is_centred_with_equal_opposite_margins_on_all_screen_shapes() {
        let cases = [
            // 1K 1920×1080 @125% (logical 1536×864, taskbar excluded)
            ((0, 0, 1920, 1020), 1.25_f32, 1400_u32, 874_u32),
            // 2K 2560×1440 @100%
            ((0, 0, 2560, 1392), 1.0, 1600, 1000),
            // 4K 3840×2160 @150%
            ((0, 0, 3840, 2088), 1.5, 2400, 1500),
            // 4K 3840×2160 @100%
            ((0, 0, 3840, 2064), 1.0, 1600, 1000),
            // Ultrawide 3440×1440 @100%
            ((0, 0, 3440, 1400), 1.0, 1600, 1000),
            // 16:10 1920×1200 @100%
            ((0, 0, 1920, 1160), 1.0, 1402, 1000),
            // Small laptop 1366×768 @100%
            ((0, 0, 1366, 728), 1.0, 994, 622),
        ];
        for ((wx, wy, ww, wh), scale, want_w, want_h) in cases {
            let ((pw, ph), (x, y)) =
                fit_window_layout((wx, wy, ww, wh), scale).expect("valid work area");
            assert_eq!((pw, ph), (want_w, want_h), "size for {ww}x{wh} @{scale}");
            assert!(pw <= ww as u32 && ph <= wh as u32, "fits work area");
            let left = x - wx;
            let right = wx + ww - (x + pw as i32);
            let top = y - wy;
            let bottom = wy + wh - (y + ph as i32);
            assert_eq!(left, right, "horizontal symmetry for {ww}x{wh} @{scale}");
            assert_eq!(top, bottom, "vertical symmetry for {ww}x{wh} @{scale}");
            assert!(left >= 0 && top >= 0, "inside work area");
        }
    }

    #[test]
    fn window_layout_supports_negative_and_offset_work_areas() {
        let work = (-1920, 40, 1920, 1020);
        let ((pw, ph), (x, y)) = fit_window_layout(work, 1.25).expect("valid work area");
        assert_eq!((pw, ph), (1400, 874));
        assert_eq!(x - work.0, work.0 + work.2 - (x + pw as i32));
        assert_eq!(y - work.1, work.1 + work.3 - (y + ph as i32));
        assert!(x >= work.0 && y >= work.1);
    }

    #[test]
    fn window_layout_rejects_invalid_scale_or_empty_work_area() {
        assert!(fit_window_layout((0, 0, 1920, 1020), 0.0).is_none());
        assert!(fit_window_layout((0, 0, 1920, 1020), f32::NAN).is_none());
        assert!(fit_window_layout((0, 0, 0, 1020), 1.0).is_none());
        assert!(fit_window_layout((0, 0, 1920, -1), 1.0).is_none());
    }
}

