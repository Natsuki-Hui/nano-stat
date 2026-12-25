use crate::editor::{Editor, EditorInit};
use crate::hardware::game::ForegroundApp;
use crate::hardware::types::{
    normalize_game_path, GameWhitelistEntry, HardwareOverview, MonitorSettings, RealtimeStats,
};
use crate::osd_model::{OverlayConfig, OsdFrame};
use crate::sampler::{self, SamplerContext, SamplerUi};
use crate::trace::{record, trace_file};
use crate::window_layout::fit_window_layout;
use crate::{
    game_library, launch_paths, native_ui, osd, presentation, settings, ui_bridge, AppData,
    MainWindow, MonitorData, NativeTray, Options, Theme,
};
use serde_json::json;
use slint::ComponentHandle;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Condvar, Mutex,
    },
    time::Duration,
};

/// 判断两个前台应用是否指向同一个映像路径。
fn same_app_image(a: &ForegroundApp, b: &ForegroundApp) -> bool {
    (a.path.trim().is_empty() && b.path.trim().is_empty() && a.exe.eq_ignore_ascii_case(&b.exe))
        || normalize_game_path(&a.path) == normalize_game_path(&b.path)
}

/// 在后台线程刷新本机游戏库候选缓存，避免扫描磁盘阻塞 UI 线程。
///
/// `generation` 用于丢弃过期扫描结果：用户在扫描途中关闭自动发现或再次点“重新扫描”时，
/// 旧线程返回后不会覆盖较新的状态。
fn refresh_discovered(
    discovered: &Arc<Mutex<Vec<GameWhitelistEntry>>>,
    game_rev: &Arc<AtomicU64>,
    generation: &Arc<AtomicU64>,
    scanning: &Arc<AtomicBool>,
    enabled: bool,
) {
    let seq = generation.fetch_add(1, Ordering::SeqCst) + 1;
    if !enabled {
        scanning.store(false, Ordering::Release);
        *discovered.lock().unwrap_or_else(|p| p.into_inner()) = Vec::new();
        game_rev.fetch_add(1, Ordering::Release);
        return;
    }
    scanning.store(true, Ordering::Release);
    // 扫描开始即通知界面显示“扫描中”，避免用户点击后看不到任何反馈。
    game_rev.fetch_add(1, Ordering::Release);
    let slot = discovered.clone();
    let rev = game_rev.clone();
    let gen = generation.clone();
    let busy = scanning.clone();
    std::thread::spawn(move || {
        let found = game_library::discover();
        if gen.load(Ordering::SeqCst) == seq {
            *slot.lock().unwrap_or_else(|p| p.into_inner()) = found;
            busy.store(false, Ordering::Release);
            rev.fetch_add(1, Ordering::Release);
        }
    });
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
        config: impl FnOnce(Option<&RealtimeStats>) -> OverlayConfig,
        clear_osd: impl FnOnce(OverlayConfig),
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

/// Slint 事件循环适配器：把采样线程的输出端口接到主窗口模型。
///
/// 保持采样线程与 Slint 类型解耦，UI 关闭时所有调用安全退化为无操作或返回 `false`。
struct SlintSamplerUi {
    ui: slint::Weak<MainWindow>,
}
impl SamplerUi for SlintSamplerUi {
    fn overview(&self, overview: &HardwareOverview) -> bool {
        let overview = overview.clone();
        self.ui
            .upgrade_in_event_loop(move |ui| ui_bridge::overview(&ui, &overview))
            .is_ok()
    }

    fn readings(
        &self,
        stats: &RealtimeStats,
        history: [Vec<f32>; 2],
        gpu_available: bool,
    ) -> bool {
        let stats = stats.clone();
        self.ui
            .upgrade_in_event_loop(move |ui| ui_bridge::readings(&ui, &stats, history, gpu_available))
            .is_ok()
    }

    fn osd_error(&self, message: String) {
        let _ = self
            .ui
            .upgrade_in_event_loop(move |ui| ui.global::<MonitorData>().set_save_error(message.into()));
    }

    fn clear_stale(&self, error: &str) {
        let error = error.to_owned();
        let _ = self.ui.upgrade_in_event_loop(move |ui| {
            ui_bridge::clear_stale(&ui, &error);
            ui.global::<AppData>().set_loading(false);
        });
    }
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
    let active = Arc::new(Mutex::new(initial.clone()));
    let latest = Arc::new(Mutex::new(None::<RealtimeStats>));
    let sampler_failure = Arc::new(Mutex::new(None::<String>));
    let overview_state = Arc::new(Mutex::new(None::<HardwareOverview>));
    let discovered = Arc::new(Mutex::new(Vec::new()));
    let pending_candidate = Arc::new(Mutex::new(None::<ForegroundApp>));
    let recent_foreground = Arc::new(Mutex::new(None::<ForegroundApp>));
    let game_rev = Arc::new(AtomicU64::new(1));
    let scan_gen = Arc::new(AtomicU64::new(0));
    let game_scanning = Arc::new(AtomicBool::new(false));
    if initial.auto_discover_games {
        refresh_discovered(&discovered, &game_rev, &scan_gen, &game_scanning, true);
    }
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
    let editor = Rc::new(Editor::new(EditorInit {
        store: Arc::new(Mutex::new(store)),
        initial,
        active: active.clone(),
        latest: latest.clone(),
        force_osd: force_osd.clone(),
        sender: overlay.borrow().sender(),
        wake: signal.clone(),
        forced_anchor: options.osd_anchor_pid,
        discovered: discovered.clone(),
        scanning: game_scanning.clone(),
        pending_candidate: pending_candidate.clone(),
        recent_foreground: recent_foreground.clone(),
    }));
    editor.sync(&ui);
    if let Some(warning) = warning {
        ui.global::<MonitorData>().set_save_error(warning.into());
    }

    let weak = ui.as_weak();
    let edit = editor.clone();
    let discovered_change = discovered.clone();
    let game_rev_change = game_rev.clone();
    let scan_gen_change = scan_gen.clone();
    let game_scanning_change = game_scanning.clone();
    ui.global::<MonitorData>().on_change(move |field, value| {
        if let Some(ui) = weak.upgrade() {
            if field.as_str() == "enabled" {
                edit.force_osd.store(false, Ordering::Release);
            }
            let immediate = field.as_str() == "enabled" || field.as_str() == "auto_discover_games";
            let next = ui_bridge::mutate(&edit.draft.borrow(), field.as_str(), value);
            edit.edit(&ui, next, immediate);
            if field.as_str() == "auto_discover_games" {
                let enabled = edit.draft.borrow().auto_discover_games;
                refresh_discovered(&discovered_change, &game_rev_change, &scan_gen_change, &game_scanning_change, enabled);
                edit.sync_game_state(&ui);
            }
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
    let discovered_refresh = discovered.clone();
    let game_rev_refresh = game_rev.clone();
    let scan_gen_refresh = scan_gen.clone();
    let game_scanning_refresh = game_scanning.clone();
    ui.global::<MonitorData>().on_refresh_settings(move || {
        if let Some(ui) = weak.upgrade() {
            edit.reload(&ui);
            let enabled = edit.draft.borrow().auto_discover_games;
            refresh_discovered(&discovered_refresh, &game_rev_refresh, &scan_gen_refresh, &game_scanning_refresh, enabled);
            edit.sync_game_state(&ui);
        }
    });

    // 游戏白名单：重新扫描本机游戏库（只更新未启用候选）。
    let weak = ui.as_weak();
    let edit = editor.clone();
    let discovered_scan = discovered.clone();
    let game_rev_scan = game_rev.clone();
    let scan_gen_scan = scan_gen.clone();
    let game_scanning_scan = game_scanning.clone();
    ui.global::<MonitorData>().on_rescan_games(move || {
        if let Some(ui) = weak.upgrade() {
            let enabled = edit.draft.borrow().auto_discover_games;
            refresh_discovered(&discovered_scan, &game_rev_scan, &scan_gen_scan, &game_scanning_scan, enabled);
            edit.sync_game_state(&ui);
        }
    });

    // 把最近一个非 NanoStat 前台应用加入白名单。
    let weak = ui.as_weak();
    let edit = editor.clone();
    let recent_add = recent_foreground.clone();
    let pending_add_recent = pending_candidate.clone();
    let game_rev_add_recent = game_rev.clone();
    ui.global::<MonitorData>().on_add_recent_game(move || {
        if let Some(ui) = weak.upgrade() {
            let Some(app) = recent_add.lock().unwrap_or_else(|p| p.into_inner()).clone() else {
                return;
            };
            let entry = ui_bridge::app_entry(&app, "manual");
            let key = ui_bridge::entry_key(&entry);
            let next = ui_bridge::add_game(&edit.draft.borrow(), entry);
            edit.edit(&ui, next, true);
            let applied = edit
                .draft
                .borrow()
                .game_whitelist
                .iter()
                .any(|item| ui_bridge::entry_key(item) == key);
            if applied {
                let mut pending = pending_add_recent.lock().unwrap_or_else(|p| p.into_inner());
                if pending.as_ref().is_some_and(|item| same_app_image(item, &app)) {
                    *pending = None;
                }
                game_rev_add_recent.fetch_add(1, Ordering::Release);
                edit.sync_game_state(&ui);
            }
        }
    });

    // 把当前待确认的疑似游戏加入白名单（用户确认前绝不贴靠）。
    let weak = ui.as_weak();
    let edit = editor.clone();
    let pending_confirm = pending_candidate.clone();
    let game_rev_confirm = game_rev.clone();
    ui.global::<MonitorData>().on_add_candidate_game(move || {
        if let Some(ui) = weak.upgrade() {
            let Some(app) = pending_confirm.lock().unwrap_or_else(|p| p.into_inner()).clone() else {
                return;
            };
            let entry = ui_bridge::app_entry(&app, "manual");
            let key = ui_bridge::entry_key(&entry);
            let next = ui_bridge::add_game(&edit.draft.borrow(), entry);
            edit.edit(&ui, next, true);
            let applied = edit
                .draft
                .borrow()
                .game_whitelist
                .iter()
                .any(|item| ui_bridge::entry_key(item) == key);
            if applied {
                *pending_confirm.lock().unwrap_or_else(|p| p.into_inner()) = None;
                game_rev_confirm.fetch_add(1, Ordering::Release);
                edit.sync_game_state(&ui);
            }
        }
    });

    // 忽略疑似游戏：记录路径，之后不再提示，也绝不贴靠。
    let weak = ui.as_weak();
    let edit = editor.clone();
    let pending_ignore = pending_candidate.clone();
    let game_rev_ignore = game_rev.clone();
    ui.global::<MonitorData>().on_ignore_candidate(move || {
        if let Some(ui) = weak.upgrade() {
            let Some(app) = pending_ignore.lock().unwrap_or_else(|p| p.into_inner()).clone() else {
                return;
            };
            let entry = ui_bridge::app_entry(&app, "manual");
            let next = ui_bridge::ignore_game(&edit.draft.borrow(), &entry);
            edit.edit(&ui, next, true);
            if edit.draft.borrow().excluded_game_paths.iter().any(|path| {
                normalize_game_path(path) == normalize_game_path(&app.path)
            }) {
                *pending_ignore.lock().unwrap_or_else(|p| p.into_inner()) = None;
                game_rev_ignore.fetch_add(1, Ordering::Release);
                edit.sync_game_state(&ui);
            }
        }
    });

    // 移除已启用条目。
    let weak = ui.as_weak();
    let edit = editor.clone();
    let game_rev_remove = game_rev.clone();
    ui.global::<MonitorData>().on_remove_game(move |key| {
        if let Some(ui) = weak.upgrade() {
            let next = ui_bridge::remove_game(&edit.draft.borrow(), key.as_str());
            edit.edit(&ui, next, true);
            game_rev_remove.fetch_add(1, Ordering::Release);
            edit.sync_game_state(&ui);
        }
    });

    // 启用游戏库候选。
    let weak = ui.as_weak();
    let edit = editor.clone();
    let discovered_enable = discovered.clone();
    let pending_enable = pending_candidate.clone();
    let game_rev_enable = game_rev.clone();
    ui.global::<MonitorData>().on_enable_game(move |key| {
        if let Some(ui) = weak.upgrade() {
            let found = discovered_enable
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .iter()
                .find(|entry| ui_bridge::entry_key(entry) == key.as_str())
                .cloned();
            let Some(entry) = found else {
                return;
            };
            let entry_key = ui_bridge::entry_key(&entry);
            let next = ui_bridge::add_game(&edit.draft.borrow(), entry);
            edit.edit(&ui, next, true);
            let applied = edit
                .draft
                .borrow()
                .game_whitelist
                .iter()
                .any(|item| ui_bridge::entry_key(item) == entry_key);
            if applied {
                let normalized = normalize_game_path(key.as_str().trim_start_matches("path:"));
                let mut pending = pending_enable.lock().unwrap_or_else(|p| p.into_inner());
                if pending
                    .as_ref()
                    .is_some_and(|item| normalize_game_path(&item.path) == normalized)
                {
                    *pending = None;
                }
                game_rev_enable.fetch_add(1, Ordering::Release);
                edit.sync_game_state(&ui);
            }
        }
    });

    // 忽略游戏库候选（写入 excluded，不再反复推荐）。
    let weak = ui.as_weak();
    let edit = editor.clone();
    let discovered_ignore = discovered.clone();
    let game_rev_ignore_game = game_rev.clone();
    ui.global::<MonitorData>().on_ignore_game(move |key| {
        if let Some(ui) = weak.upgrade() {
            let found = discovered_ignore
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .iter()
                .find(|entry| ui_bridge::entry_key(entry) == key.as_str())
                .cloned();
            let Some(entry) = found else {
                return;
            };
            let next = ui_bridge::ignore_game(&edit.draft.borrow(), &entry);
            edit.edit(&ui, next, true);
            game_rev_ignore_game.fetch_add(1, Ordering::Release);
            edit.sync_game_state(&ui);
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

    let runtime_ui = force_osd.clone();
    let sampling_demand = Arc::new(AtomicBool::new(true));
    let worker = sampler::spawn(SamplerContext {
        resources,
        game_capture,
        forced_anchor: options.osd_anchor_pid,
        active: active.clone(),
        latest: latest.clone(),
        failure: sampler_failure.clone(),
        overview: overview_state.clone(),
        signal: signal.clone(),
        refresh: refresh.clone(),
        demand: sampling_demand.clone(),
        force_osd: force_osd.clone(),
        sender: editor.sender.clone(),
        trace,
        ui: Arc::new(SlintSamplerUi { ui: ui.as_weak() }),
        pending_candidate: pending_candidate.clone(),
        recent_foreground: recent_foreground.clone(),
        game_rev: game_rev.clone(),
    })?;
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
    let game_rev_ui = game_rev.clone();
    let last_game_rev = Cell::new(0u64);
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
                let (stats, message) = settings::publish_settings(&editing.active, None, |settings| {
                    plan_sample_tick(
                        &editing.latest,
                        settings,
                        failure.as_deref(),
                        chrono::Utc::now().timestamp_millis(),
                        monitor_page,
                        || osd_owner.borrow().diagnostics().visible,
                        |stats| editing.config(settings, stats),
                        |config| {
                            let _ = editing.sender.update(OsdFrame::default(), config);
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
                        // 疑似游戏/最近前台/白名单共享状态变化时按需刷新游戏卡片，
                        // 避免每 250ms 重建列表干扰点击。
                        let rev = game_rev_ui.load(Ordering::Acquire);
                        if rev != last_game_rev.get() {
                            last_game_rev.set(rev);
                            editing.sync_game_state(&ui);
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
    use crate::editor::DraftCheckpoint;
    use crate::hardware::types::OsdScope;
    use crate::osd_model::{OverlayConfig, OverlayPosition};
    use crate::osd_policy::{
        anchor_for, force_top_center_for_non_game, osd_enabled_for, osd_frame_for,
    };
    use crate::sampler::retire_sampler;
    use crate::window_layout::adaptive_window_size;
    use settings::publish_settings;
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
        let mut config = OverlayConfig {
            position: OverlayPosition::BottomLeft,
            ..Default::default()
        };
        force_top_center_for_non_game(&mut config, Some(&stats));
        assert_eq!(config.position, OverlayPosition::TopCenter);
        // 游戏状态不改写位置设置，沿用游戏自身的位置逻辑。
        stats.desktop_active = false;
        stats.is_game_active = true;
        let mut game_config = OverlayConfig {
            position: OverlayPosition::BottomLeft,
            ..Default::default()
        };
        force_top_center_for_non_game(&mut game_config, Some(&stats));
        assert_eq!(game_config.position, OverlayPosition::BottomLeft);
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
                    OverlayConfig::default()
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

