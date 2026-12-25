//! 设置编辑控制器：草稿/脏标记/延迟提交/磁盘重载与 OSD 发布。
//!
//! 该模块把原本内嵌在 `app::run` 中的编辑生命周期独立出来。它只通过
//! `settings`、`presentation`、`osd_policy` 与 `ui_bridge` 协作，
//! 不直接操作 Win32 窗口、采集线程或托盘。

use crate::hardware::game::ForegroundApp;
use crate::hardware::types::{GameWhitelistEntry, MonitorSettings, RealtimeStats};
use crate::osd_model::{OverlayConfig, OsdFrame};
use crate::osd_policy::{config_for, osd_frame_for};
use crate::{osd, presentation, settings, ui_bridge, MainWindow, MonitorData};
use slint::ComponentHandle;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Condvar, Mutex,
    },
    time::Duration,
};

pub(crate) struct DraftCheckpoint {
    settings: MonitorSettings,
    was_dirty: bool,
}
impl DraftCheckpoint {
    /// 把新设置写进草稿并标记为脏，同时留下可用于回滚的快照。
    ///
    /// 参数：`draft` 为界面草稿，`dirty` 为脏标记，`next` 为要应用的新设置。
    /// 返回：改动前的快照，供 `finish` 在保存失败时回滚。
    pub(crate) fn apply(
        draft: &RefCell<MonitorSettings>,
        dirty: &Cell<bool>,
        next: MonitorSettings,
    ) -> Self {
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
    pub(crate) fn finish(
        self,
        saved: bool,
        draft: &RefCell<MonitorSettings>,
        dirty: &Cell<bool>,
    ) -> bool {
        if !saved {
            *draft.borrow_mut() = self.settings;
            dirty.set(self.was_dirty);
        }
        saved
    }
}

pub(crate) struct EditorInit {
    pub(crate) store: Arc<Mutex<settings::SettingsStore>>,
    pub(crate) initial: MonitorSettings,
    pub(crate) active: Arc<Mutex<MonitorSettings>>,
    pub(crate) latest: Arc<Mutex<Option<RealtimeStats>>>,
    pub(crate) force_osd: Arc<AtomicBool>,
    pub(crate) sender: osd::OverlaySender,
    pub(crate) wake: Arc<(Mutex<bool>, Condvar)>,
    pub(crate) forced_anchor: Option<u32>,
    pub(crate) discovered: Arc<Mutex<Vec<GameWhitelistEntry>>>,
    pub(crate) scanning: Arc<AtomicBool>,
    pub(crate) pending_candidate: Arc<Mutex<Option<ForegroundApp>>>,
    pub(crate) recent_foreground: Arc<Mutex<Option<ForegroundApp>>>,
}

pub(crate) struct Editor {
    pub(crate) store: Arc<Mutex<settings::SettingsStore>>,
    pub(crate) active: Arc<Mutex<MonitorSettings>>,
    pub(crate) scanning: Arc<AtomicBool>,
    pub(crate) draft: Rc<RefCell<MonitorSettings>>,
    pub(crate) latest: Arc<Mutex<Option<RealtimeStats>>>,
    dirty: Cell<bool>,
    pub(crate) force_osd: Arc<AtomicBool>,
    pub(crate) sender: osd::OverlaySender,
    pub(crate) wake: Arc<(Mutex<bool>, Condvar)>,
    pub(crate) timer: Rc<slint::Timer>,
    /// `--osd-anchor-pid` 指定的诊断窗口；`None` 表示跟随真实游戏进程。
    forced_anchor: Option<u32>,
    discovered: Arc<Mutex<Vec<GameWhitelistEntry>>>,
    pending_candidate: Arc<Mutex<Option<ForegroundApp>>>,
    recent_foreground: Arc<Mutex<Option<ForegroundApp>>>,
}
impl Editor {
    pub(crate) fn new(init: EditorInit) -> Self {
        Self {
            store: init.store,
            active: init.active,
            draft: Rc::new(RefCell::new(init.initial)),
            latest: init.latest,
            dirty: Cell::new(false),
            force_osd: init.force_osd,
            sender: init.sender,
            wake: init.wake,
            timer: Rc::new(slint::Timer::default()),
            forced_anchor: init.forced_anchor,
            discovered: init.discovered,
            scanning: init.scanning,
            pending_candidate: init.pending_candidate,
            recent_foreground: init.recent_foreground,
        }
    }
    /// 由当前设置与给定样本合成一份 OSD 配置。
    ///
    /// 参数：`s` 为要采用的监控设置；`stats` 为调用方已经取得的样本快照。
    /// 返回：含启用状态、贴靠锚点与样式的 `OverlayConfig`。
    /// 注意：`--show-osd` 只是临时强制开启，不写回配置；本函数不获取 `latest` 锁，
    /// 允许调用方在同一作用域内使用已读取的样本，避免同线程重复加锁死锁。
    pub(crate) fn config(
        &self,
        s: &MonitorSettings,
        stats: Option<&RealtimeStats>,
    ) -> OverlayConfig {
        config_for(
            s,
            stats,
            self.force_osd.load(Ordering::Acquire),
            self.forced_anchor,
        )
    }
    /// 把草稿设置与最新样本同步到界面控件。
    ///
    /// 参数：`ui` 为主窗口。
    /// 注意：会重建传感器列表模型，拖拽进行中不应调用（会打断正被按住的芯片）。
    pub(crate) fn sync(&self, ui: &MainWindow) {
        let stats = self
            .latest
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone();
        let draft = self.draft.borrow().clone();
        ui_bridge::sync_settings(ui, &draft, stats.as_ref());
        self.sync_games_with(ui, &draft);
    }

    /// 用给定设置与共享状态刷新游戏白名单卡片。
    fn sync_games_with(&self, ui: &MainWindow, draft: &MonitorSettings) {
        let discovered = self
            .discovered
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone();
        let candidate = self
            .pending_candidate
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone();
        let recent = self
            .recent_foreground
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone();
        let scanning = self.scanning.load(Ordering::Acquire);
        ui_bridge::sync_game_whitelist(
            ui,
            draft,
            &discovered,
            scanning,
            candidate.as_ref(),
            recent.as_ref(),
        );
    }

    /// 只刷新游戏白名单/疑似提示区域（由采样线程状态变化触发）。
    pub(crate) fn sync_game_state(&self, ui: &MainWindow) {
        let draft = self.draft.borrow().clone();
        self.sync_games_with(ui, &draft);
    }
    /// 发布当前生效设置，并按新配置刷新一帧 OSD。
    ///
    /// 参数：`replacement` 为 `Some` 时替换生效设置，`None` 表示只重放当前设置。
    /// 返回：OSD 更新失败时返回错误文本。
    /// 注意：持有发布锁期间不得调用任何界面属性设置器，避免锁序反转。
    pub(crate) fn publish(&self, replacement: Option<MonitorSettings>) -> Result<(), String> {
        settings::publish_settings(&self.active, replacement, |current| {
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
            let frame: OsdFrame = osd_frame_for(&config, current, fresh, now);
            self.sender.update(frame, config)
        })
    }
    /// 把草稿提交到磁盘并发布。
    ///
    /// 参数：`ui` 为主窗口（失败时用于显示错误）。
    /// 返回：保存并发布成功为 `true`；失败时 `false`，且草稿保持不变。
    /// 副作用：停止延迟提交计时器、写配置文件、唤醒采集线程。
    pub(crate) fn commit(&self, ui: &MainWindow) -> bool {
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
    pub(crate) fn flush(&self, ui: &MainWindow) -> bool {
        !self.dirty.get() || self.commit(ui)
    }

    /// 从磁盘重新读取设置并刷新界面。
    ///
    /// 参数：`ui` 为主窗口。
    /// 副作用：覆盖内存中的存储与草稿，并重新发布 OSD 配置。
    /// 注意：读取前会先 `flush`；若存在未保存改动且保存失败，则整体放弃重载。
    pub(crate) fn reload(&self, ui: &MainWindow) {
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
    pub(crate) fn edit(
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