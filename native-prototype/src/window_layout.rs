//! 主窗口布局计算：纯函数，不依赖 Slint、Win32 或运行状态。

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
pub(crate) fn adaptive_window_size(usable_w: f32, usable_h: f32) -> (f32, f32) {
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
pub(crate) fn fit_window_layout(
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