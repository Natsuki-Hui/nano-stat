//! OSD 展示策略层：只决定“显示什么、锚在哪里、是否贴顶、是否排版”，
//! 不创建窗口、不持有 GDI 资源、也不操作 Slint 控件。
//!
//! 依赖方向：`osd_policy -> hardware::types / osd_model / presentation / window_probe`。
//! 应用装配层和后台采集线程都调用这里的统一配置入口，避免两处策略漂移。

use crate::hardware::types::{is_render_mode, MonitorSettings, OsdScope, RealtimeStats};
use crate::osd_model::{Anchor, OsdFrame, OverlayConfig, OverlayPosition};
use crate::{presentation, window_probe};

/// 按用户选择的显示范围决定是否显示 OSD。
///
/// `requested` 对应用户设置里的 OSD 开关；`forced` 为诊断用强制显示
/// （`--show-osd` / `--osd-anchor-pid`），不写回用户配置。
pub(crate) fn osd_enabled_for(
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
pub(crate) fn anchor_for(stats: Option<&RealtimeStats>, forced: Option<u32>) -> Option<Anchor> {
    if let Some(pid) = forced {
        return window_probe::window_client_rect(pid);
    }
    let stats = stats?;
    if stats.is_game_active {
        return stats
            .game_pid
            .and_then(window_probe::window_client_rect);
    }
    None
}

/// 非游戏程序与桌面始终把 OSD 固定在屏幕顶部居中，不随位置设置或前台窗口漂移。
pub(crate) fn force_top_center_for_non_game(
    config: &mut OverlayConfig,
    stats: Option<&RealtimeStats>,
) {
    if stats.is_some_and(|s| !s.is_game_active) {
        config.position = OverlayPosition::TopCenter;
    }
}

/// 当前激活的游戏是否已识别出受支持的图形渲染模式。
///
/// 参数：`stats` 为最近一次硬件采样，`None` 或非游戏场景返回 `false`。
pub(crate) fn render_mode_detected(stats: Option<&RealtimeStats>) -> bool {
    stats.is_some_and(|s| s.is_game_active && is_render_mode(s.graphics_api.as_deref()))
}

/// 检测到受支持的渲染模式时，把 OSD 固定贴靠到目标窗口客户区顶部中间。
///
/// 参数：`config` 为即将发送给浮层的配置；`stats` 为当前采样快照。
/// 注意：只在游戏场景且渲染模式明确命中时覆盖用户选择的其他边角位置；
/// 桌面场景继续遵循设置中的位置。
pub(crate) fn dock_into_window_top(config: &mut OverlayConfig, stats: Option<&RealtimeStats>) {
    if render_mode_detected(stats) {
        config.position = OverlayPosition::TopCenter;
    }
}

/// 构造要提交给 OSD 线程的帧；不可见的浮层不付任何文本排版成本。
///
/// 参数：`config` 为本次更新配置；`settings` 为生效设置；`stats` 为已通过新鲜度
/// 检查的样本；`now_ms` 为当前时间。`config.enabled` 为假时直接返回空帧，
/// 让 OSD 线程走隐藏路径，避免每秒为不可见 OSD 分配并格式化全部监控项。
pub(crate) fn osd_frame_for(
    config: &OverlayConfig,
    settings: &MonitorSettings,
    stats: Option<&RealtimeStats>,
    now_ms: i64,
) -> OsdFrame {
    if !config.enabled {
        return OsdFrame::default();
    }
    stats
        .map(|value| presentation::osd_frame(value, settings, now_ms))
        .unwrap_or_default()
}

/// 合成一份完整的运行时 OSD 配置：用户样式 + 可见性 + 锚点 + 停靠规则。
///
/// 编辑器发布路径与后台采样路径共用本入口，确保两条路径的位置口径永远一致：
/// 仅游戏窗口紧贴客户区顶部居中；桌面与普通软件锚定整屏、同样贴屏幕顶边居中。
pub(crate) fn config_for(
    settings: &MonitorSettings,
    stats: Option<&RealtimeStats>,
    forced_osd: bool,
    forced_anchor: Option<u32>,
) -> OverlayConfig {
    let mut config = presentation::overlay_config(settings);
    let forced = forced_osd || forced_anchor.is_some();
    config.enabled = osd_enabled_for(stats, config.enabled, forced, settings.osd_scope);
    config.anchor = anchor_for(stats, forced_anchor);
    config.docked = true;
    dock_into_window_top(&mut config, stats);
    force_top_center_for_non_game(&mut config, stats);
    config
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hardware::types::MonitorPosition;
    use crate::presentation::fixture_stats;

    #[test]
    fn config_for_keeps_non_game_docked_top_center_and_respects_scope() {
        let settings = MonitorSettings {
            position: MonitorPosition::BottomLeft,
            osd_scope: OsdScope::GameOnly,
            ..Default::default()
        };
        let mut stats = fixture_stats();
        stats.is_game_active = false;
        stats.desktop_active = false;

        let config = config_for(&settings, Some(&stats), false, None);
        assert!(!config.enabled, "非游戏场景在仅游戏范围下应隐藏");
        assert_eq!(config.position, OverlayPosition::TopCenter);
        assert!(config.anchor.is_none());
        assert!(config.docked);

        let forced = config_for(&settings, Some(&stats), true, None);
        assert!(forced.enabled, "诊断强制开关只影响可见性，不写回用户设置");
        assert_eq!(forced.position, OverlayPosition::TopCenter);
        assert!(forced.docked);
    }

    #[test]
    fn config_for_keeps_game_style_position_when_no_render_mode_evidence() {
        let settings = MonitorSettings {
            position: MonitorPosition::BottomLeft,
            osd_scope: OsdScope::GameOnly,
            ..Default::default()
        };
        let mut stats = fixture_stats();
        stats.is_game_active = true;
        stats.game_pid = None;
        stats.graphics_api = None;

        let config = config_for(&settings, Some(&stats), false, None);
        assert!(config.enabled);
        assert_eq!(config.position, OverlayPosition::BottomLeft);
        assert!(config.anchor.is_none());
        assert!(config.docked);
    }
}