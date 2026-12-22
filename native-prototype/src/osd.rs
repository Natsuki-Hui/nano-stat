//! Independent, non-injected Win32 OSD. This module does not depend on Slint,
//! Tauri, WebView2, hardware collection, or a game's graphics API. Topmost
//! desktop/borderless-window composition is supported; exclusive-fullscreen
//! coverage is deliberately not promised.
//!
//! `update` accepts an asynchronous, bounded/latest-wins frame. Rendering failures
//! are reported in diagnostics (and by `wait_for_idle`), not on the producer's
//! thread. `opacity` is a **background-only percentage**, 0..=100. `gap` is a
//! 96-DPI logical pixel distance between received segments/blocks, between rows,
//! and for horizontal panel padding. Each row centers the visible ink of its
//! fields on one axis. Each row is exactly as tall as its tallest visible glyph
//! run, with no vertical padding. The panel touches the client edge.
//!
//! All HWND/GDI ownership stays on one private, blocking Win32 message thread.
//! Only integer HWND values and Rust-owned text cross threads. Shutdown signals
//! that thread, waits at most three seconds, and joins it after its native thread
//! handle is signalled. A timeout is an error, never permission to terminate a
//! thread/process; an explicit caller can retry shutdown on the retained owner.
//!
//! API references were checked against the locally cached windows **0.59.0**:
//! - https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-updatelayeredwindow
//! - https://learn.microsoft.com/windows/win32/api/wingdi/ns-wingdi-blendfunction
//! - https://learn.microsoft.com/windows/win32/api/wingdi/nf-wingdi-createdibsection
//! - https://learn.microsoft.com/windows/win32/winmsg/window-features#layered-windows
//! - https://learn.microsoft.com/windows/win32/hidpi/high-dpi-improvements-for-desktop-applications

use serde::Serialize;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayPosition {
    TopCenter,
    BottomCenter,
    LeftCenter,
    RightCenter,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// 悬浮面板要贴住的屏幕矩形（物理像素）。
///
/// 有游戏时这是游戏窗口的**客户区**（不含标题栏与边框），面板的八个方位都相对它
/// 计算，于是面板会紧贴游戏画面而不是贴整个屏幕。没游戏时为 `None`，退回整块屏。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Anchor {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OverlayConfig {
    pub enabled: bool,
    pub position: OverlayPosition,
    /// Font em height in logical pixels at 96 DPI, not typographic points.
    pub font_size: u8,
    /// Logical pixels between segments/blocks and rows, and at the left/right edges.
    pub gap: u8,
    /// Black background opacity percentage. Text is not faded by this value.
    pub opacity: u8,
    /// 要贴住的窗口客户区；`None` 表示按整块显示器摆位。
    pub anchor: Option<Anchor>,
    /// `true`：贴靠目标顶部（游戏/诊断）；`false`：在目标区域或屏幕内留白悬浮（桌面/软件/应用）。
    pub docked: bool,
}

impl Default for OverlayConfig {
    /// 默认启用、顶部居中、字号 13、间距 5、背景 70% 不透明。
    fn default() -> Self {
        Self {
            enabled: true,
            position: OverlayPosition::TopCenter,
            font_size: 13,
            gap: 5,
            opacity: 70,
            anchor: None,
            docked: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OsdSegment {
    pub text: String,
    /// Unmodified presentation-layer RGB, not COLORREF/BGR order.
    pub color: [u8; 3],
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OsdFrame {
    pub rows: Vec<Vec<OsdSegment>>,
    /// Segment indexes starting each indivisible family block in each source row.
    /// An empty outer vector, or an empty row entry, keeps legacy segment wrapping.
    pub block_starts: Vec<Vec<usize>>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct OverlayDiagnostics {
    pub hwnd: isize,
    pub visible: bool,
    pub dpi: u32,
    pub topmost: bool,
    pub mouse_passthrough: bool,
    pub no_activate: bool,
    /// Actual HWND dimensions; a hidden live window is reduced to 1 x 1.
    pub width: i32,
    pub height: i32,
    pub last_error: Option<String>,
    pub x: i32,
    pub y: i32,
    pub monitor_bounds: [i32; 4],
    pub content_width: i32,
    pub content_height: i32,
    pub clipped: bool,
    pub font_pixels: i32,
    pub font_face: String,
    pub background_alpha: u8,
    pub ex_style: u32,
    pub worker_thread_id: u32,
    pub worker_running: bool,
    pub per_monitor_v2: bool,
    pub submitted_updates: u64,
    pub processed_sequence: u64,
    pub coalesced_updates: u64,
    pub drawn_frames: u64,
    pub rows_rendered: usize,
    /// Owned DIB storage only; never a full-desktop GPU texture.
    pub allocated_bitmap_bytes: usize,
    pub foreground_before_show: Option<isize>,
    pub foreground_after_show: Option<isize>,
    pub foreground_unchanged_on_last_show: Option<bool>,
}

/// An optional no-input probe of this module's own HWND, not mouse automation.
#[derive(Clone, Debug, Serialize)]
pub struct OverlayVerification {
    pub hwnd: isize,
    pub process_id: u32,
    pub window_process_id: u32,
    pub ex_style: u32,
    pub layered: bool,
    pub topmost: bool,
    pub mouse_passthrough: bool,
    pub no_activate: bool,
    pub tool_window: bool,
    pub hittest: isize,
    pub visible: bool,
    pub foreground_before: isize,
    pub foreground_after: isize,
    pub foreground_unchanged: bool,
    pub foreground_before_show: Option<isize>,
    pub foreground_after_show: Option<isize>,
    pub foreground_unchanged_on_last_show: Option<bool>,
}

/// 设置界面允许的最大字号。
pub(crate) const MAX_FONT_SIZE: u8 = 20;
const MAX_ROWS: usize = 64;
const MAX_SEGMENTS: usize = 512;
const MAX_SEGMENT_UTF16: usize = 8192;
const MAX_FRAME_UTF16: usize = 65_536;
const MAX_SURFACE_PIXELS: usize = 4_194_304;

/// 判断整帧是否没有任何非空白文本（空帧必须隐藏浮层）。
fn frame_is_empty(frame: &OsdFrame) -> bool {
    !frame
        .rows
        .iter()
        .flatten()
        .any(|segment| !segment.text.trim().is_empty())
}

/// 判断单行是否没有任何非空白文本（空行不参与布局）。
fn row_is_empty(row: &[OsdSegment]) -> bool {
    !row.iter().any(|segment| !segment.text.trim().is_empty())
}

/// 在送入工作线程前校验帧与配置的合法性。`返回`：越界或非法时返回错误文本，绝不带病绘制。`注意`：行数/分段数/文本长度都有硬上限，防止异常数据撑爆 GDI 资源。
fn validate_update(frame: &OsdFrame, config: &OverlayConfig) -> Result<(), String> {
    if config.font_size == 0 {
        return Err("OSD font_size must be at least one logical pixel".into());
    }
    if config.opacity > 100 {
        return Err("OSD opacity is a background percentage in 0..=100".into());
    }
    if frame.rows.len() > MAX_ROWS {
        return Err(format!("OSD frame exceeds {MAX_ROWS} rows"));
    }
    if !frame.block_starts.is_empty() && frame.block_starts.len() != frame.rows.len() {
        return Err("OSD block boundaries must match the source rows".into());
    }
    for (index, row) in frame.rows.iter().enumerate() {
        validate_block_starts(
            row.len(),
            frame
                .block_starts
                .get(index)
                .map(Vec::as_slice)
                .unwrap_or(&[]),
        )?;
    }
    let mut segments = 0usize;
    let mut units = 0usize;
    for segment in frame.rows.iter().flatten() {
        segments += 1;
        if segments > MAX_SEGMENTS {
            return Err(format!("OSD frame exceeds {MAX_SEGMENTS} segments"));
        }
        if segment.text.chars().any(char::is_control) {
            return Err("OSD text must be single-line and contain no control characters".into());
        }
        let length = segment.text.encode_utf16().count();
        if length > MAX_SEGMENT_UTF16 {
            return Err(format!(
                "OSD segment exceeds {MAX_SEGMENT_UTF16} UTF-16 units"
            ));
        }
        units += length;
        if units > MAX_FRAME_UTF16 {
            return Err(format!("OSD frame exceeds {MAX_FRAME_UTF16} UTF-16 units"));
        }
    }
    Ok(())
}

/// 把逻辑像素按 DPI 换算成物理像素（四舍五入到最近整数）。`参数`：`value` 为逻辑值，`dpi` 为当前显示器 DPI。`返回`：物理像素；DPI 为 0 或结果溢出时返回错误。
fn scale_logical(value: u32, dpi: u32) -> Result<i32, String> {
    if dpi == 0 {
        return Err("OSD received an invalid zero DPI".into());
    }
    let pixels = (u64::from(value) * u64::from(dpi) + 48) / 96;
    i32::try_from(pixels).map_err(|_| "OSD scaled pixel size overflow".into())
}

/// 把界面上的不透明度百分比换算成 0–255 的 alpha。`参数`：`opacity` 为 0–100 的百分比（越界按 100 处理）。`返回`：四舍五入后的背景 alpha。`注意`：只作用于背景，不淡化文字。
fn background_alpha(opacity: u8) -> u8 {
    ((u16::from(opacity.min(100)) * 255 + 50) / 100) as u8
}

/// Antialiased coverage of a rounded rectangle at one pixel centre.
///
/// Only the four `radius * radius` corner boxes differ from a plain rectangle,
/// so the renderer can skip every other pixel. This reproduces the original
/// panel's CSS `border-radius: 3px`; the radius arrives already DPI-scaled.
fn rounded_corner_coverage(x: i32, y: i32, width: i32, height: i32, radius: i32) -> u8 {
    if width <= 0 || height <= 0 {
        return 255;
    }
    let radius = radius.min(width / 2).min(height / 2);
    if radius <= 0 {
        return 255;
    }
    let corner = f64::from(radius);
    let centre_x = f64::from(x) + 0.5;
    let centre_y = f64::from(y) + 0.5;
    let dx = if centre_x < corner {
        corner - centre_x
    } else if centre_x > f64::from(width) - corner {
        centre_x - (f64::from(width) - corner)
    } else {
        return 255; // Outside every horizontal corner band.
    };
    let dy = if centre_y < corner {
        corner - centre_y
    } else if centre_y > f64::from(height) - corner {
        centre_y - (f64::from(height) - corner)
    } else {
        return 255;
    };
    let distance = (dx * dx + dy * dy).sqrt();
    let coverage = (corner + 0.5 - distance).clamp(0.0, 1.0);
    (coverage * 255.0).round() as u8
}

/// Clip the finished surface to the panel's rounded corners.
///
/// This runs *after* glyph compositing, so a glyph that reaches a corner is cut
/// exactly as CSS clips it: colour channels and alpha are scaled together, which
/// keeps the premultiplied BGRA invariant instead of fading text toward black.
fn apply_rounded_corners(pixels: &mut [u32], width: i32, height: i32, radius: i32) {
    if width <= 0 || height <= 0 {
        return;
    }
    let radius = radius.min(width / 2).min(height / 2);
    if radius <= 0 {
        return;
    }
    let width_usize = width as usize;
    let height_usize = height as usize;
    if pixels.len() < width_usize.saturating_mul(height_usize) {
        return;
    }
    let band = radius as usize;
    for y in 0..height_usize {
        let vertical_band = y < band || y + band >= height_usize;
        if !vertical_band {
            continue; // Rows between the corner bands are fully covered.
        }
        for x in 0..width_usize {
            if x >= band && x + band < width_usize {
                continue; // Columns between the corner bands too.
            }
            let coverage = rounded_corner_coverage(x as i32, y as i32, width, height, radius);
            if coverage == 255 {
                continue;
            }
            let scale =
                |channel: u8| ((u16::from(channel) * u16::from(coverage) + 127) / 255) as u8;
            let index = y * width_usize + x;
            let [blue, green, red, alpha] = pixels[index].to_le_bytes();
            pixels[index] =
                u32::from_le_bytes([scale(blue), scale(green), scale(red), scale(alpha)]);
        }
    }
}

/// 把颜色通道按 alpha 预乘（四舍五入）。`返回`：`channel * alpha / 255` 的结果，用于维持预乘 BGRA 不变量。
fn mul_alpha(channel: u8, alpha: u8) -> u8 {
    ((u16::from(channel) * u16::from(alpha) + 127) / 255) as u8
}

/// Premultiplied BGRA source-over. The glyph coverage, not the panel opacity,
/// controls the text source. A fully covered glyph pixel is always alpha=255.
fn composite_glyph(destination: u32, rgb: [u8; 3], coverage: u8) -> u32 {
    let inverse = 255 - coverage;
    let destination = destination.to_le_bytes();
    let blue =
        u16::from(mul_alpha(rgb[2], coverage)) + u16::from(mul_alpha(destination[0], inverse));
    let green =
        u16::from(mul_alpha(rgb[1], coverage)) + u16::from(mul_alpha(destination[1], inverse));
    let red =
        u16::from(mul_alpha(rgb[0], coverage)) + u16::from(mul_alpha(destination[2], inverse));
    let alpha = u16::from(coverage) + u16::from(mul_alpha(destination[3], inverse));
    u32::from_le_bytes([blue as u8, green as u8, red as u8, alpha as u8])
}

/// 把 GDI 字形掩码像素换算成 0–255 覆盖率。`参数`：`mask` 为掩码 BGRA 值。`返回`：RGB 三通道均值（四舍五入），作为抗锯齿覆盖率。
fn mask_coverage(mask: u32) -> u8 {
    let channels = mask.to_le_bytes();
    ((u16::from(channels[0]) + u16::from(channels[1]) + u16::from(channels[2]) + 1) / 3) as u8
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MonitorBounds {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl MonitorBounds {
    /// 取显示器矩形的宽高（i64 防止相减溢出）。`返回`：非正或越界时返回错误文本。
    fn dimensions(self) -> Result<(i64, i64), String> {
        let width = i64::from(self.right) - i64::from(self.left);
        let height = i64::from(self.bottom) - i64::from(self.top);
        if width <= 0 || height <= 0 || width > i64::from(i32::MAX) || height > i64::from(i32::MAX)
        {
            return Err("OSD primary monitor bounds are invalid".into());
        }
        Ok((width, height))
    }

    /// 转成 `[left, top, right, bottom]` 数组，供诊断字段使用。
    fn array(self) -> [i32; 4] {
        [self.left, self.top, self.right, self.bottom]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Placement {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    clipped: bool,
}

/// 把游戏窗口矩形裁进显示器范围，得到面板真正的摆位基准。
///
/// 贴到目标窗口客户区的可见部分；小窗按自身宽度换行，不因尺寸小而退回桌面。
fn anchor_bounds(anchor: Option<Anchor>, monitor: MonitorBounds) -> MonitorBounds {
    let Some(anchor) = anchor else {
        return monitor;
    };
    let left = anchor.left.max(monitor.left);
    let top = anchor.top.max(monitor.top);
    let right = anchor.right.min(monitor.right);
    let bottom = anchor.bottom.min(monitor.bottom);
    if right > left && bottom > top {
        MonitorBounds {
            left,
            top,
            right,
            bottom,
        }
    } else {
        monitor
    }
}

/// 桌面、普通软件和应用中的悬浮面板与区域边缘保持的逻辑间距（96 DPI 下的像素）。
const FLOATING_EDGE_MARGIN_LOGICAL: u32 = 16;

/// 把摆位区域四边向内收缩 `margin` 物理像素，避免 OSD 贴边。
///
/// 区域太小放不下双边距时保持原区域，绝不产生负宽高或把面板推到屏幕外。
fn inset_bounds(bounds: MonitorBounds, margin: i32) -> MonitorBounds {
    if margin <= 0 {
        return bounds;
    }
    let left = bounds.left.saturating_add(margin);
    let top = bounds.top.saturating_add(margin);
    let right = bounds.right.saturating_sub(margin);
    let bottom = bounds.bottom.saturating_sub(margin);
    if right > left && bottom > top {
        MonitorBounds {
            left,
            top,
            right,
            bottom,
        }
    } else {
        bounds
    }
}

/// 非贴靠场景（桌面、软件、应用）按当前 DPI 内缩后的摆位区域。
fn floating_bounds(bounds: MonitorBounds, dpi: u32) -> Result<MonitorBounds, String> {
    let margin = scale_logical(FLOATING_EDGE_MARGIN_LOGICAL, dpi)?;
    Ok(inset_bounds(bounds, margin))
}

/// 按九宫格位置计算面板在给定区域内的物理坐标。`参数`：`bounds` 为摆位基准，`content_width`/`content_height` 为内容尺寸，`position` 为九宫格位置。`返回`：含坐标、尺寸与是否被裁切的 `Placement`；内容超出屏幕时会被夹紧。
fn place_overlay(
    bounds: MonitorBounds,
    content_width: i64,
    content_height: i64,
    position: OverlayPosition,
) -> Result<Placement, String> {
    let (monitor_width, monitor_height) = bounds.dimensions()?;
    if content_width <= 0 || content_height <= 0 {
        return Err("OSD nonempty content must have positive dimensions".into());
    }
    let width = content_width.min(monitor_width);
    let height = content_height.min(monitor_height);
    let left = i64::from(bounds.left);
    let top = i64::from(bounds.top);
    let right = i64::from(bounds.right) - width;
    let bottom = i64::from(bounds.bottom) - height;
    let center_x = left + (monitor_width - width) / 2;
    let center_y = top + (monitor_height - height) / 2;
    let (x, y) = match position {
        OverlayPosition::TopCenter => (center_x, top),
        OverlayPosition::BottomCenter => (center_x, bottom),
        OverlayPosition::LeftCenter => (left, center_y),
        OverlayPosition::RightCenter => (right, center_y),
        OverlayPosition::TopLeft => (left, top),
        OverlayPosition::TopRight => (right, top),
        OverlayPosition::BottomLeft => (left, bottom),
        OverlayPosition::BottomRight => (right, bottom),
    };
    Ok(Placement {
        x: x as i32,
        y: y as i32,
        width: width as i32,
        height: height as i32,
        clipped: width != content_width || height != content_height,
    })
}

/// 计算 DIB 需要的像素总数，并拒绝超出上限的画布。`参数`：`width`/`height` 为物理像素尺寸。`返回`：像素个数；非正或超过 `MAX_SURFACE_PIXELS` 时返回错误。
fn surface_pixels(width: i32, height: i32) -> Result<usize, String> {
    if width <= 0 || height <= 0 {
        return Err("OSD DIB dimensions must be positive".into());
    }
    let pixels = (width as usize)
        .checked_mul(height as usize)
        .filter(|pixels| *pixels <= MAX_SURFACE_PIXELS)
        .ok_or_else(|| format!("OSD DIB exceeds {MAX_SURFACE_PIXELS} pixels"))?;
    Ok(pixels)
}

/// 校验“不可拆分家族块”的起始索引序列。`参数`：`segment_count` 为该行分段数，`starts` 为块起点索引。`返回`：必须从 0 开始、严格递增且不越界，否则返回错误。`注意`：宁可拒绝也不能丢分段。
fn validate_block_starts(segment_count: usize, starts: &[usize]) -> Result<(), String> {
    if segment_count > MAX_SEGMENTS || starts.len() > MAX_SEGMENTS {
        return Err(format!(
            "OSD frame exceeds {MAX_SEGMENTS} segments or block starts"
        ));
    }
    if !starts.is_empty()
        && (starts.len() > segment_count
            || starts[0] != 0
            || starts.last().is_some_and(|start| *start >= segment_count)
            || starts.windows(2).any(|pair| pair[0] >= pair[1]))
    {
        return Err(
            "OSD block starts must be increasing valid segment indexes starting at zero".into(),
        );
    }
    Ok(())
}

/// 计算一行可用的最大宽度（扣除左右边距）。`参数`：`monitor_width` 为基准宽度，`gap` 为单侧边距。`返回`：不小于 0 的可用宽度；输入非法时返回错误。
fn available_row_width(monitor_width: i64, gap: i32) -> Result<i64, String> {
    if monitor_width <= 0 || gap < 0 {
        return Err("OSD monitor width or gap is invalid".into());
    }
    Ok((monitor_width - 2 * i64::from(gap)).max(0))
}

/// Return contiguous, nonempty source ranges. A too-wide family falls back to
/// whole segments; even one segment wider than the monitor advances the cursor.
fn wrapped_segment_ranges(
    widths: &[i32],
    block_starts: &[usize],
    available_width: i64,
    gap: i32,
) -> Result<Vec<std::ops::Range<usize>>, String> {
    if available_width < 0 {
        return Err("OSD available row width was negative".into());
    }
    validate_block_starts(widths.len(), block_starts)?;
    measured_row_width(widths, gap)?;
    let starts: Vec<usize> = if block_starts.is_empty() {
        (0..widths.len()).collect()
    } else {
        block_starts.to_vec()
    };
    let mut rows = Vec::new();
    let mut row_start = 0;
    let mut row_end = 0;
    let mut row_width = 0;
    for (block_index, &block_start) in starts.iter().enumerate() {
        let block_end = starts.get(block_index + 1).copied().unwrap_or(widths.len());
        let block_width = measured_row_width(&widths[block_start..block_end], gap)?;
        if block_width <= available_width {
            let boundary_gap = if row_end > row_start {
                i64::from(gap)
            } else {
                0
            };
            if row_end > row_start && row_width + boundary_gap + block_width > available_width {
                rows.push(row_start..row_end);
                row_start = block_start;
                row_end = block_start;
                row_width = 0;
            }
            if row_end > row_start {
                row_width += i64::from(gap);
            }
            row_width += block_width;
            row_end = block_end;
        } else {
            if row_end > row_start {
                rows.push(row_start..row_end);
            }
            row_start = block_start;
            row_end = block_start;
            row_width = 0;
            for (index, width) in widths.iter().enumerate().take(block_end).skip(block_start) {
                let width = i64::from(*width);
                if row_end > row_start && row_width + i64::from(gap) + width > available_width {
                    rows.push(row_start..row_end);
                    row_start = index;
                    row_end = index;
                    row_width = 0;
                }
                if row_end > row_start {
                    row_width += i64::from(gap);
                }
                row_width += width;
                row_end = index + 1;
            }
        }
    }
    if row_end > row_start {
        rows.push(row_start..row_end);
    }
    Ok(rows)
}

/// 实际可见墨迹的上下沿（下沿不含），不把字框的空白或行距算进去。
fn glyph_ink_rows(pixels: &[u32], stride: usize, width: usize) -> Option<(usize, usize)> {
    if width == 0 || width > stride {
        return None;
    }
    let has_ink = |row: &[u32]| row[..width].iter().any(|pixel| mask_coverage(*pixel) != 0);
    let mut rows = pixels.chunks_exact(stride);
    let top = rows.position(has_ink)?;
    let remaining = rows.len();
    let bottom = rows.rev().position(has_ink).map_or(top + 1, |from_end| {
        top + 1 + remaining - from_end
    });
    Some((top, bottom))
}

#[derive(Debug, PartialEq, Eq)]
struct CenteredInk {
    source_y: usize,
    line_y: usize,
    height: usize,
    half_pixel: bool,
}

/// 把单个字段的墨迹中线放进行盒中线。奇偶性不同时用半像素平移，
/// 而不是让某个字段向上或向下偏半格；GDI 的字号与字形保持不变。
fn centered_ink_rows(
    line_height: i32,
    ink_top: usize,
    ink_bottom: usize,
) -> Result<CenteredInk, String> {
    if line_height <= 0 || ink_bottom <= ink_top {
        return Err("OSD ink bounds or line height are invalid".into());
    }
    let ink_height = ink_bottom - ink_top;
    let line_height = line_height as usize;
    let height = ink_height.min(line_height);
    let free = line_height - height;
    Ok(CenteredInk {
        source_y: ink_top + (ink_height - height) / 2,
        line_y: free / 2,
        height,
        half_pixel: !free.is_multiple_of(2),
    })
}

/// 面板高度受窗口限制时，优先保留靠锚点的内容，而不是总裁掉最底行。
fn first_row_y(content_height: i64, visible_height: i32, position: OverlayPosition) -> i64 {
    let overflow = (content_height - i64::from(visible_height)).max(0);
    match position {
        OverlayPosition::TopCenter | OverlayPosition::TopLeft | OverlayPosition::TopRight => 0,
        OverlayPosition::BottomCenter | OverlayPosition::BottomLeft | OverlayPosition::BottomRight => -overflow,
        OverlayPosition::LeftCenter | OverlayPosition::RightCenter => -(overflow / 2),
    }
}

/// 计算一组分段排成一行时的总宽度（含间隔）。`参数`：`widths` 为各段宽度，`gap` 为段间隔。`返回`：总宽度；负数或溢出时返回错误。
fn measured_row_width(widths: &[i32], gap: i32) -> Result<i64, String> {
    if gap < 0 || widths.iter().any(|width| *width < 0) {
        return Err("OSD text extent or gap was negative".into());
    }
    Ok(widths.iter().map(|width| i64::from(*width)).sum::<i64>()
        + i64::from(gap) * widths.len().saturating_sub(1) as i64)
}

/// 计算一个家族块的整体尺寸。`参数`：`widths` 为块内各段宽度，`gap` 为段间隔，`row_height` 为行高。`返回`：`(块宽, 块高)`；空块或非法输入返回错误。
fn measured_block_size(
    row_widths: &[i64],
    row_heights: &[i32],
    gap: i32,
    overhang: i32,
) -> Result<Option<(i64, i64)>, String> {
    if row_widths.len() != row_heights.len()
        || gap < 0
        || overhang < 0
        || row_widths.iter().any(|width| *width < 0)
        || row_heights.iter().any(|height| *height <= 0)
    {
        return Err("OSD measured block is invalid".into());
    }
    let Some(width) = row_widths.iter().max() else {
        return Ok(None);
    };
    let width = *width + 2 * i64::from(gap) + i64::from(overhang);
    let height = row_heights
        .iter()
        .map(|height| i64::from(*height))
        .sum::<i64>()
        + i64::from(gap) * row_heights.len().saturating_sub(1) as i64;
    // A nonempty combining-character run may have zero advance width.
    Ok(Some((width.max(1), height.max(1))))
}

#[cfg(windows)]
pub use win32::{foreground_window_client_rect, window_client_rect, NativeOverlay, OverlaySender};

#[cfg(windows)]
mod win32 {
    use super::*;
    use std::ffi::c_void;
    use std::os::windows::io::AsRawHandle;
    use std::panic::{catch_unwind, AssertUnwindSafe};
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
    use std::sync::{Arc, Condvar, Mutex, MutexGuard};
    use std::thread::{self, JoinHandle};
    use std::time::{Duration, Instant};
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{
        BOOL, COLORREF, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WAIT_OBJECT_0,
        WAIT_TIMEOUT, WPARAM,
    };
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::{GetCurrentThreadId, WaitForSingleObject};
    use windows::Win32::UI::HiDpi::{
        GetDpiForWindow, SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT,
        DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    };
    use windows::Win32::UI::WindowsAndMessaging::*;

    const MSG_UPDATE: u32 = WM_APP + 0x651;
    const MSG_STOP: u32 = WM_APP + 0x652;
    const MSG_REFRESH: u32 = WM_APP + 0x653;
    const SHUTDOWN_MS: u32 = 3000;
    const STARTUP_TIMEOUT: Duration = Duration::from_secs(5);
    static CLASS_SEQUENCE: AtomicU64 = AtomicU64::new(1);

    /// 获取互斥锁，中毒时取回内部数据而不是继续 panic。`返回`：互斥守卫。
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
        mutex
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// 把最近一次 Win32 错误格式化成可读文本。`参数`：`api` 为调用点名称。`返回`：`"<api>: <错误码/描述>"`。
fn api_error(api: &str) -> String {
        format!("{api}: {}", windows::core::Error::from_win32())
    }

    /// 检查返回 `BOOL` 的 Win32 调用是否成功。`参数`：`value` 为返回值，`api` 为调用点名称。`返回`：成功为 `Ok`，失败返回 `api_error`。
fn check_bool(value: BOOL, api: &str) -> Result<(), String> {
        if value.as_bool() {
            Ok(())
        } else {
            Err(api_error(api))
        }
    }

    struct Request {
        frame: OsdFrame,
        config: OverlayConfig,
        sequence: u64,
    }

    #[derive(Default)]
    struct Mailbox {
        hwnd: isize,
        thread_id: u32,
        accepting: bool,
        pending: Option<Request>,
        wake_posted: bool,
        sequence: u64,
    }

    struct Shared {
        gate: Mutex<Mailbox>,
        diagnostics: Mutex<OverlayDiagnostics>,
        changed: Condvar,
        cancel: AtomicBool,
        /// One notification token, plus one replaceable latest frame, bounds memory.
        wake: SyncSender<()>,
    }

    impl Shared {
        /// 记录错误并唤醒等待方。`参数`：`error` 为错误文本。
    fn set_error(&self, error: String) {
            lock(&self.diagnostics).last_error = Some(error);
            self.changed.notify_all();
        }

        /// 标记工作线程已结束并唤醒等待方。
    fn finished(&self) {
            let mut mailbox = lock(&self.gate);
            mailbox.accepting = false;
            mailbox.hwnd = 0;
            mailbox.pending = None;
            mailbox.wake_posted = false;
            let mut diagnostics = lock(&self.diagnostics);
            diagnostics.hwnd = 0;
            diagnostics.visible = false;
            diagnostics.width = 0;
            diagnostics.height = 0;
            diagnostics.topmost = false;
            diagnostics.mouse_passthrough = false;
            diagnostics.no_activate = false;
            diagnostics.worker_running = false;
            diagnostics.allocated_bitmap_bytes = 0;
            diagnostics.rows_rendered = 0;
            self.changed.notify_all();
        }
    }

    pub struct NativeOverlay {
        shared: Arc<Shared>,
        worker: Option<JoinHandle<Result<(), String>>>,
    }

    /// Clone + Send + Sync without asserting that a Windows HWND itself is Send.
    #[derive(Clone)]
    pub struct OverlaySender {
        shared: Arc<Shared>,
    }

    impl NativeOverlay {
        /// 非 Windows 平台无法创建浮层，直接返回错误。
        pub fn new() -> Result<Self, String> {
            let (wake, notifications) = mpsc::sync_channel(1);
            let (ready, startup) = mpsc::sync_channel(1);
            let shared = Arc::new(Shared {
                gate: Mutex::new(Mailbox::default()),
                diagnostics: Mutex::new(OverlayDiagnostics::default()),
                changed: Condvar::new(),
                cancel: AtomicBool::new(false),
                wake,
            });
            let thread_shared = Arc::clone(&shared);
            let worker = thread::Builder::new()
                .name("nanostat-native-osd".into())
                .spawn(move || {
                    // Never unwind across WNDPROC. Its implementation below is
                    // stateless/non-panicking; this guard handles Rust-side work.
                    let result = catch_unwind(AssertUnwindSafe(|| {
                        worker_main(&thread_shared, notifications, &ready)
                    }))
                    .unwrap_or_else(|_| Err("native OSD message thread panicked".into()));
                    if let Err(error) = &result {
                        thread_shared.set_error(error.clone());
                        let _ = ready.try_send(Err(error.clone()));
                    }
                    thread_shared.finished();
                    result
                })
                .map_err(|error| format!("cannot spawn native OSD thread: {error}"))?;
            let mut overlay = Self {
                shared,
                worker: Some(worker),
            };
            match startup.recv_timeout(STARTUP_TIMEOUT) {
                Ok(Ok(())) => Ok(overlay),
                Ok(Err(error)) => {
                    let cleanup = overlay.shutdown();
                    Err(match cleanup {
                        Ok(()) => error,
                        Err(cleanup) if cleanup == error => error,
                        Err(cleanup) => format!("{error}; cleanup: {cleanup}"),
                    })
                }
                Err(error) => {
                    let message =
                        format!("native OSD startup did not finish within five seconds: {error}");
                    let cleanup = overlay.shutdown();
                    Err(match cleanup {
                        Ok(()) => message,
                        Err(cleanup) => format!("{message}; cleanup: {cleanup}"),
                    })
                }
            }
        }

        /// 非 Windows 平台的占位发送器。
        pub fn sender(&self) -> OverlaySender {
            OverlaySender {
                shared: Arc::clone(&self.shared),
            }
        }

        /// 非 Windows 平台返回默认诊断，表示浮层不存在。
        pub fn diagnostics(&self) -> OverlayDiagnostics {
            lock(&self.shared.diagnostics).clone()
        }

        /// Optional test/report barrier. It waits for the latest update accepted
        /// before this call, not for concurrent future updates; it does not poll.
        pub fn wait_for_idle(&self, timeout: Duration) -> Result<(), String> {
            let target = lock(&self.shared.gate).sequence;
            let deadline = Instant::now()
                .checked_add(timeout)
                .ok_or_else(|| "OSD wait timeout overflow".to_string())?;
            let mut diagnostics = lock(&self.shared.diagnostics);
            loop {
                if diagnostics.processed_sequence >= target {
                    return match &diagnostics.last_error {
                        Some(error) => Err(error.clone()),
                        None => Ok(()),
                    };
                }
                if !diagnostics.worker_running {
                    return Err(diagnostics
                        .last_error
                        .clone()
                        .unwrap_or_else(|| "native OSD thread is closed".into()));
                }
                let remaining = deadline.saturating_duration_since(Instant::now());
                if remaining.is_zero() {
                    return Err("native OSD update barrier timed out".into());
                }
                let (next, timed) = self
                    .shared
                    .changed
                    .wait_timeout(diagnostics, remaining)
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                diagnostics = next;
                if timed.timed_out() && diagnostics.processed_sequence < target {
                    return Err("native OSD update barrier timed out".into());
                }
            }
        }

        /// Read styles and synchronously ask only our HWND for WM_NCHITTEST.
        /// No cursor movement, UIA, SendInput, focus restoration, or foreign HWND
        /// messaging is performed. The message has a 250 ms timeout.
        /// 非 Windows 平台无法做无输入验收。
        pub fn verify_no_input(&self) -> Result<OverlayVerification, String> {
            let mailbox = lock(&self.shared.gate);
            if !mailbox.accepting || mailbox.hwnd == 0 {
                return Err("native OSD HWND is closed".into());
            }
            let hwnd = HWND(mailbox.hwnd as *mut c_void);
            unsafe {
                let mut window_process_id = 0;
                GetWindowThreadProcessId(hwnd, Some(&mut window_process_id));
                let process_id = std::process::id();
                if window_process_id != process_id {
                    return Err("refusing to inspect an HWND not owned by this process".into());
                }
                let foreground_before = GetForegroundWindow().0 as isize;
                let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
                let mut hittest = 0usize;
                let result = SendMessageTimeoutW(
                    hwnd,
                    WM_NCHITTEST,
                    WPARAM(0),
                    LPARAM(0),
                    SMTO_ABORTIFHUNG | SMTO_BLOCK,
                    250,
                    Some(&mut hittest),
                );
                if result.0 == 0 {
                    return Err(api_error("SendMessageTimeoutW(WM_NCHITTEST, own HWND)"));
                }
                let foreground_after = GetForegroundWindow().0 as isize;
                let diagnostics = lock(&self.shared.diagnostics).clone();
                Ok(OverlayVerification {
                    hwnd: mailbox.hwnd,
                    process_id,
                    window_process_id,
                    ex_style,
                    layered: ex_style & WS_EX_LAYERED.0 != 0,
                    topmost: ex_style & WS_EX_TOPMOST.0 != 0,
                    mouse_passthrough: ex_style & WS_EX_TRANSPARENT.0 != 0,
                    no_activate: ex_style & WS_EX_NOACTIVATE.0 != 0,
                    tool_window: ex_style & WS_EX_TOOLWINDOW.0 != 0,
                    hittest: hittest as isize,
                    visible: IsWindowVisible(hwnd).as_bool(),
                    foreground_before,
                    foreground_after,
                    foreground_unchanged: foreground_before == foreground_after,
                    foreground_before_show: diagnostics.foreground_before_show,
                    foreground_after_show: diagnostics.foreground_after_show,
                    foreground_unchanged_on_last_show: diagnostics
                        .foreground_unchanged_on_last_show,
                })
            }
        }

        /// 非 Windows 平台无需清理。
        pub fn shutdown(&mut self) -> Result<(), String> {
            let Some(worker) = self.worker.as_ref() else {
                return Ok(());
            };
            self.shared.cancel.store(true, Ordering::Release);
            {
                // Serializes producers with shutdown; a stale HWND can never be
                // posted to after the owner starts destroying its own window.
                let mut mailbox = lock(&self.shared.gate);
                if mailbox.thread_id != 0 && mailbox.thread_id == unsafe { GetCurrentThreadId() } {
                    return Err("cannot join the OSD thread from itself".into());
                }
                mailbox.accepting = false;
                mailbox.pending = None;
                let posted = if mailbox.hwnd != 0 {
                    unsafe {
                        PostMessageW(
                            Some(HWND(mailbox.hwnd as *mut c_void)),
                            MSG_STOP,
                            WPARAM(0),
                            LPARAM(0),
                        )
                    }
                    .is_ok()
                } else {
                    false
                };
                if !posted && mailbox.thread_id != 0 {
                    // Only the exact native thread created by this owner.
                    let _ = unsafe {
                        PostThreadMessageW(mailbox.thread_id, WM_QUIT, WPARAM(0), LPARAM(0))
                    };
                }
            }
            // A channel "done" sent immediately before thread return would
            // still leave a scheduling race before join. Wait for actual native
            // thread termination instead, then join cannot block on rendering.
            let waited =
                unsafe { WaitForSingleObject(HANDLE(worker.as_raw_handle()), SHUTDOWN_MS) };
            if waited == WAIT_TIMEOUT {
                let error = "native OSD shutdown exceeded 3000 ms; owner retained for retry (no forced termination)".to_string();
                self.shared.set_error(error.clone());
                return Err(error);
            }
            if waited != WAIT_OBJECT_0 {
                let error = api_error("WaitForSingleObject(own OSD thread)");
                self.shared.set_error(error.clone());
                return Err(error);
            }
            self.worker
                .take()
                .expect("worker is present until joined")
                .join()
                .unwrap_or_else(|_| Err("native OSD thread panicked while joining".into()))
        }
    }

    /// 析构时尽力关闭工作线程；失败只记录，绝不强杀进程或无限等待。
    /// 析构时尽力关闭工作线程；失败只记录，绝不强杀进程或无限等待。
    impl Drop for NativeOverlay {
        fn drop(&mut self) {
            if self.worker.is_some() {
                if let Err(error) = self.shutdown() {
                    // Never force-kill a process (including other NanoStat
                    // instances), and never turn Drop into an unbounded join.
                    eprintln!("NanoStat native OSD cleanup: {error}");
                }
            }
        }
    }

    impl OverlaySender {
        /// 提交一帧更新（可跨线程调用）。`参数`：`frame` 为内容帧，`config` 为渲染配置。`返回`：成功投递为 `Ok`；已关闭、校验失败或投递失败返回错误。`注意`：新帧会覆盖尚未处理的旧帧（合并更新），并用 `PostMessage` 唤醒工作线程。
        pub fn update(&self, frame: OsdFrame, config: OverlayConfig) -> Result<(), String> {
            if let Err(error) = validate_update(&frame, &config) {
                self.shared.set_error(error.clone());
                return Err(error);
            }
            let mut mailbox = lock(&self.shared.gate);
            if !mailbox.accepting || mailbox.hwnd == 0 || self.shared.cancel.load(Ordering::Acquire)
            {
                return Err("native OSD is closed; update rejected".into());
            }
            mailbox.sequence = mailbox
                .sequence
                .checked_add(1)
                .ok_or_else(|| "native OSD update sequence exhausted".to_string())?;
            let sequence = mailbox.sequence;
            let superseded = mailbox.pending.is_some();
            mailbox.pending = Some(Request {
                frame,
                config,
                sequence,
            });
            {
                let mut diagnostics = lock(&self.shared.diagnostics);
                diagnostics.submitted_updates = sequence;
                if superseded {
                    diagnostics.coalesced_updates = diagnostics.coalesced_updates.saturating_add(1);
                }
            }
            if mailbox.wake_posted {
                return Ok(());
            }
            match self.shared.wake.try_send(()) {
                Ok(()) | Err(TrySendError::Full(())) => {}
                Err(TrySendError::Disconnected(())) => {
                    mailbox.pending = None;
                    mailbox.accepting = false;
                    let error = "native OSD notification channel is closed".to_string();
                    self.shared.set_error(error.clone());
                    return Err(error);
                }
            }
            match unsafe {
                PostMessageW(
                    Some(HWND(mailbox.hwnd as *mut c_void)),
                    MSG_UPDATE,
                    WPARAM(0),
                    LPARAM(0),
                )
            } {
                Ok(()) => {
                    mailbox.wake_posted = true;
                    Ok(())
                }
                Err(error) => {
                    mailbox.pending = None;
                    // Leave wake_posted false: a later call can post a fresh
                    // wake even if the bounded channel still contains a token.
                    let error = format!("PostMessageW(OSD update): {error}");
                    let mut diagnostics = lock(&self.shared.diagnostics);
                    diagnostics.processed_sequence = sequence;
                    diagnostics.last_error = Some(error.clone());
                    self.shared.changed.notify_all();
                    Err(error)
                }
            }
        }
    }

    struct DpiContextGuard {
        previous: DPI_AWARENESS_CONTEXT,
        v2: bool,
    }

    impl DpiContextGuard {
        /// 把当前线程切到 Per-Monitor V2 DPI 感知，并记住原上下文。`返回`：失败时返回错误文本。
        /// 创建分层、置顶、鼠标穿透、不激活的工具窗口。`参数`：`class` 为窗口类，`bounds` 为初始位置，`shared` 为共享状态。`返回`：创建失败时返回错误文本。
        fn new() -> Result<Self, String> {
            unsafe {
                let previous =
                    SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
                if !previous.0.is_null() {
                    return Ok(Self { previous, v2: true });
                }
                let previous =
                    SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE);
                if previous.0.is_null() {
                    return Err(api_error("SetThreadDpiAwarenessContext"));
                }
                Ok(Self {
                    previous,
                    v2: false,
                })
            }
        }
    }

    /// 还原线程原来的 DPI 感知上下文。`注意`：-1 是合法的 UNAWARE 伪上下文，不能用 is_invalid 判断。
    /// 还原线程原来的 DPI 感知上下文。`注意`：-1 是合法的 UNAWARE 伪上下文，不能用 is_invalid 判断。
    impl Drop for DpiContextGuard {
        fn drop(&mut self) {
            // -1 is a valid UNAWARE pseudo-context; do not use is_invalid().
            let _ = unsafe { SetThreadDpiAwarenessContext(self.previous) };
        }
    }

    struct WindowClass {
        name: Vec<u16>,
        instance: HINSTANCE,
    }

    impl WindowClass {
        /// 注册本浮层专用的窗口类（名字含进程号/线程号/序号，避免与其它实例冲突）。`返回`：注册失败时返回错误文本。`注意`：分层窗口不能用 CS_OWNDC / CS_CLASSDC。
        /// 创建分层、置顶、鼠标穿透、不激活的工具窗口。`参数`：`class` 为窗口类，`bounds` 为初始位置，`shared` 为共享状态。`返回`：创建失败时返回错误文本。
        fn new(thread_id: u32) -> Result<Self, String> {
            let sequence = CLASS_SEQUENCE.fetch_add(1, Ordering::Relaxed);
            let name: Vec<u16> = format!(
                "NanoStat.Native.OSD.{}.{}.{}",
                std::process::id(),
                thread_id,
                sequence
            )
            .encode_utf16()
            .chain(Some(0))
            .collect();
            let instance = HINSTANCE(
                unsafe { GetModuleHandleW(None) }
                    .map_err(|error| format!("GetModuleHandleW: {error}"))?
                    .0,
            );
            let class = WNDCLASSW {
                lpfnWndProc: Some(window_proc),
                hInstance: instance,
                lpszClassName: PCWSTR(name.as_ptr()),
                // In particular, no CS_OWNDC / CS_CLASSDC on a layered HWND.
                ..Default::default()
            };
            if unsafe { RegisterClassW(&class) } == 0 {
                return Err(api_error("RegisterClassW(native OSD)"));
            }
            Ok(Self { name, instance })
        }
    }

    /// 注销窗口类，避免重复启动时类名冲突。
    /// 注销窗口类，避免重复启动时类名冲突。
    impl Drop for WindowClass {
        fn drop(&mut self) {
            let _ = unsafe { UnregisterClassW(PCWSTR(self.name.as_ptr()), Some(self.instance)) };
        }
    }

    struct OwnedWindow<'a> {
        hwnd: HWND,
        shared: &'a Shared,
    }

    impl<'a> OwnedWindow<'a> {
        /// 创建分层、置顶、鼠标穿透、不激活的工具窗口。`参数`：`class` 为窗口类，`bounds` 为初始位置，`shared` 为共享状态。`返回`：创建失败时返回错误文本。
        fn new(
            class: &WindowClass,
            bounds: MonitorBounds,
            shared: &'a Shared,
        ) -> Result<Self, String> {
            let styles = WS_EX_LAYERED
                | WS_EX_TOPMOST
                | WS_EX_TRANSPARENT
                | WS_EX_NOACTIVATE
                | WS_EX_TOOLWINDOW;
            let hwnd = unsafe {
                CreateWindowExW(
                    styles,
                    PCWSTR(class.name.as_ptr()),
                    w!("NanoStat native OSD (non-injected)"),
                    WS_POPUP,
                    bounds.left,
                    bounds.top,
                    1,
                    1,
                    None,
                    None,
                    Some(class.instance),
                    None,
                )
            }
            .map_err(|error| format!("CreateWindowExW(native OSD): {error}"))?;
            Ok(Self { hwnd, shared })
        }
    }

    /// 先停止接受更新，再销毁本进程自己的 HWND。`注意`：绝不触碰其它进程的窗口。
    /// 先停止接受更新，再销毁本进程自己的 HWND。`注意`：绝不触碰其它进程的窗口。
    impl Drop for OwnedWindow<'_> {
        fn drop(&mut self) {
            {
                let mut mailbox = lock(&self.shared.gate);
                mailbox.accepting = false;
                mailbox.hwnd = 0;
                mailbox.pending = None;
            }
            if let Err(error) = unsafe { DestroyWindow(self.hwnd) } {
                self.shared
                    .set_error(format!("DestroyWindow(own OSD HWND): {error}"));
            }
        }
    }

    unsafe extern "system" fn window_proc(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match message {
            WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_ERASEBKGND => LRESULT(1),
            WM_PAINT => {
                // UpdateLayeredWindow supplies the whole surface. Validate any
                // incidental paint region rather than building a paint loop.
                let _ = unsafe { ValidateRect(Some(hwnd), None) };
                LRESULT(0)
            }
            WM_DPICHANGED | WM_DISPLAYCHANGE | WM_SETTINGCHANGE => {
                // The overlay is anchored to rcMonitor, not to the suggested
                // WM_DPICHANGED rectangle. Re-measure/re-anchor outside WNDPROC
                // to avoid reentrant GDI rendering from SetWindowPos.
                let _ = unsafe { PostMessageW(Some(hwnd), MSG_REFRESH, wparam, LPARAM(0)) };
                LRESULT(0)
            }
            WM_CLOSE => {
                // Destruction still happens exactly once on the owner thread.
                let _ = unsafe { PostMessageW(Some(hwnd), MSG_STOP, WPARAM(0), LPARAM(0)) };
                LRESULT(0)
            }
            WM_DESTROY => {
                unsafe { PostQuitMessage(0) };
                LRESULT(0)
            }
            MSG_UPDATE | MSG_STOP | MSG_REFRESH => LRESULT(0),
            _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
        }
    }

    #[derive(Default)]
    struct MonitorSearch {
        primary: Option<MonitorBounds>,
        failed: bool,
    }

    unsafe extern "system" fn enum_monitor(
        monitor: HMONITOR,
        _dc: HDC,
        _rect: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        let search = unsafe { &mut *(data.0 as *mut MonitorSearch) };
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
            search.failed = true;
        } else if info.dwFlags & MONITORINFOF_PRIMARY != 0 {
            search.primary = Some(MonitorBounds {
                left: info.rcMonitor.left,
                top: info.rcMonitor.top,
                right: info.rcMonitor.right,
                bottom: info.rcMonitor.bottom,
            });
        }
        // Continue enumeration; FALSE also denotes deliberate termination and
        // would make distinguishing a real EnumDisplayMonitors error awkward.
        BOOL(1)
    }

    /// 系统壳层浮窗（托盘溢出、开始菜单、任务视图、输入法/菜单弹窗等）不属于应用窗口，
    /// 不能作为 OSD 的窗口内锚点，否则会缩进托盘弹窗里。
    fn is_shell_surface_class(class_name: &str) -> bool {
        let lower = class_name.to_ascii_lowercase();
        matches!(
            lower.as_str(),
            "notifyiconoverflowwindow"
                | "toplevelwindowforoverflowxamlisland"
                | "xamlexplorerhostislandwindow"
                | "windows.ui.core.corewindow"
                | "xaml_windowedpopupclass"
                | "popuphost"
                | "multitaskingviewframe"
                | "tasklistthumbnailwnd"
                | "taskswitcherwnd"
                | "foregroundstaging"
                | "shell_traywnd"
                | "shell_secondarytraywnd"
                | "progman"
                | "workerw"
        )
    }

    /// 读取窗口类名；读取失败返回 `None`。
    fn window_class_name(hwnd: HWND) -> Option<String> {
        unsafe {
            let mut buf = [0u16; 256];
            let len = GetClassNameW(hwnd, &mut buf);
            (len > 0).then(|| String::from_utf16_lossy(&buf[..len as usize]))
        }
    }

    /// 取指定顶层窗口的客户区屏幕矩形；不可见、最小化或客户区为空时返回 `None`。
    fn client_rect_of(hwnd: HWND) -> Option<Anchor> {
        unsafe {
            if hwnd.0.is_null() || IsIconic(hwnd).as_bool() || !IsWindowVisible(hwnd).as_bool() {
                return None;
            }
            let mut client = RECT::default();
            GetClientRect(hwnd, &mut client).ok()?;
            let width = client.right - client.left;
            let height = client.bottom - client.top;
            if width <= 0 || height <= 0 {
                return None;
            }
            let mut origin = POINT { x: 0, y: 0 };
            if !ClientToScreen(hwnd, &mut origin).as_bool() {
                return None;
            }
            Some(Anchor {
                left: origin.x,
                top: origin.y,
                right: origin.x + width,
                bottom: origin.y + height,
            })
        }
    }

    /// 前台是系统壳层浮窗时，沿 Z 序往下找第一个仍可见的普通应用窗口。
    ///
    /// 托盘溢出、开始菜单等壳层浮窗弹出时，原来的应用窗口仍在它后面显示；
    /// OSD 应继续留在那个应用窗口内顶部居中，而不是跳到屏幕顶端贴边或缩进浮窗。
    /// 跳过壳层窗口、本程序自己的 OSD 浮层、工具窗、无标题辅助窗和过小窗口。
    fn application_window_behind_shell(shell: HWND) -> Option<Anchor> {
        unsafe {
            let mut current = match GetWindow(shell, GW_HWNDNEXT) {
                Ok(hwnd) => hwnd,
                Err(_) => return None,
            };
            for _ in 0..512 {
                if current.0.is_null() {
                    break;
                }
                let next = GetWindow(current, GW_HWNDNEXT).ok();
                let class_name = window_class_name(current);
                let is_shell = class_name
                    .as_deref()
                    .is_some_and(is_shell_surface_class);
                let is_own_osd = class_name
                    .as_deref()
                    .is_some_and(|name| name.starts_with("NanoStat.Native.OSD."));
                let ex_style = GetWindowLongW(current, GWL_EXSTYLE) as u32;
                let is_tool = ex_style & WS_EX_TOOLWINDOW.0 != 0;
                let mut title = [0u16; 2];
                let has_title = GetWindowTextW(current, &mut title) > 0;
                if !is_shell && !is_own_osd && !is_tool && has_title {
                    if let Some(anchor) = client_rect_of(current) {
                        if anchor.right - anchor.left >= 64 && anchor.bottom - anchor.top >= 64 {
                            return Some(anchor);
                        }
                    }
                }
                match next {
                    Some(hwnd) if !hwnd.0.is_null() => current = hwnd,
                    _ => break,
                }
            }
            None
        }
    }

    /// 取当前前台窗口的**客户区**屏幕矩形（不限定进程，NanoStat 自身窗口也包含）。
    ///
    /// 非游戏程序内的 OSD 用它做顶部居中锚点，再由渲染层内缩 16px，避免贴边。
    /// 当前前台是系统壳层浮窗（如托盘溢出弹窗）时，改为锚定其后方仍在显示的应用
    /// 窗口，这样打开托盘时 OSD 继续留在原应用窗口内，不会跳到屏幕顶端或缩进托盘；
    /// 后方没有应用窗口（纯桌面）时返回 `None`，由桌面顶部居中并留边距。
    pub fn foreground_window_client_rect() -> Option<Anchor> {
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.0.is_null() || IsIconic(hwnd).as_bool() || !IsWindowVisible(hwnd).as_bool() {
                return None;
            }
            if window_class_name(hwnd)
                .as_deref()
                .is_some_and(is_shell_surface_class)
            {
                application_window_behind_shell(hwnd)
            } else {
                client_rect_of(hwnd)
            }
        }
    }

    /// 找出某个进程最值得贴住的顶层窗口，返回它的**客户区**屏幕矩形。
    ///
    /// 只接受可见、无属主（`GW_OWNER` 为空，排除对话框和工具窗）、有标题的顶层窗口，
    /// 然后取客户区面积最大的那个——游戏常见"启动器 + 游戏本体"两个窗口，大的通常是本体。
    /// 客户区而非窗口矩形，是为了让面板贴着游戏画面，而不是压在标题栏上。
    pub fn window_client_rect(pid: u32) -> Option<Anchor> {
        struct Search {
            pid: u32,
            best: Option<(i64, Anchor)>,
        }
        unsafe extern "system" fn callback(hwnd: HWND, data: LPARAM) -> BOOL {
            let search = &mut *(data.0 as *mut Search);
            let mut owner = 0u32;
            let _ = GetWindowThreadProcessId(hwnd, Some(&mut owner));
            if owner != search.pid
                || !IsWindowVisible(hwnd).as_bool()
                || IsIconic(hwnd).as_bool()
                || !GetWindow(hwnd, GW_OWNER).unwrap_or_default().0.is_null()
            {
                return BOOL(1);
            }
            let mut title = [0u16; 2];
            if GetWindowTextW(hwnd, &mut title) == 0 {
                return BOOL(1);
            }
            let mut client = RECT::default();
            if GetClientRect(hwnd, &mut client).is_err() {
                return BOOL(1);
            }
            let width = i64::from(client.right - client.left);
            let height = i64::from(client.bottom - client.top);
            if width <= 0 || height <= 0 {
                return BOOL(1);
            }
            let mut origin = POINT { x: 0, y: 0 };
            if !ClientToScreen(hwnd, &mut origin).as_bool() {
                return BOOL(1);
            }
            let area = width * height;
            if search.best.as_ref().is_none_or(|(best, _)| area > *best) {
                search.best = Some((
                    area,
                    Anchor {
                        left: origin.x,
                        top: origin.y,
                        right: origin.x + width as i32,
                        bottom: origin.y + height as i32,
                    },
                ));
            }
            BOOL(1)
        }
        let mut search = Search { pid, best: None };
        let ok = unsafe {
            EnumWindows(
                Some(callback),
                LPARAM(&mut search as *mut Search as isize),
            )
        };
        ok.ok().and_then(|()| search.best).map(|(_, anchor)| anchor)
    }

    
    /// 取主显示器的物理边界。`返回`：找不到主屏或尺寸非法时返回错误文本。
    fn primary_monitor() -> Result<MonitorBounds, String> {
        let mut search = MonitorSearch::default();
        check_bool(
            unsafe {
                EnumDisplayMonitors(
                    None,
                    None,
                    Some(enum_monitor),
                    LPARAM(&mut search as *mut _ as isize),
                )
            },
            "EnumDisplayMonitors",
        )?;
        let bounds = search.primary.ok_or_else(|| {
            if search.failed {
                "GetMonitorInfoW could not locate the primary monitor".to_string()
            } else {
                "Windows reported no primary monitor".to_string()
            }
        })?;
        bounds.dimensions()?;
        Ok(bounds)
    }

    /// 优先选与目标窗口相交面积最大的屏幕；不让副屏窗口上的 OSD 跑到主屏。
    fn overlay_monitor(anchor: Option<Anchor>) -> Result<MonitorBounds, String> {
        if let Some(anchor) = anchor {
            let rect = RECT { left: anchor.left, top: anchor.top, right: anchor.right, bottom: anchor.bottom };
            if rect.right > rect.left && rect.bottom > rect.top {
                let monitor = unsafe { MonitorFromRect(&rect, MONITOR_DEFAULTTONULL) };
                if !monitor.0.is_null() {
                    let mut info = MONITORINFO {
                        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                        ..Default::default()
                    };
                    check_bool(unsafe { GetMonitorInfoW(monitor, &mut info) }, "GetMonitorInfoW(OSD target)")?;
                    let rect = info.rcMonitor;
                    let bounds = MonitorBounds { left: rect.left, top: rect.top, right: rect.right, bottom: rect.bottom };
                    bounds.dimensions()?;
                    return Ok(bounds);
                }
            }
        }
        primary_monitor()
    }

    struct MemoryDc(HDC);

    impl MemoryDc {
        /// 创建与屏幕兼容的内存 DC，并强制成从左到右的布局。
        /// 返回：失败时返回错误文本；成功时由 `Drop` 负责释放。
        fn new() -> Result<Self, String> {
            let dc = unsafe { CreateCompatibleDC(None) };
            if dc.is_invalid() {
                return Err(api_error("CreateCompatibleDC"));
            }
            let result = Self(dc);
            if unsafe { SetLayout(dc, DC_LAYOUT(0)) } == u32::MAX {
                return Err(api_error("SetLayout(LTR memory DC)"));
            }
            Ok(result)
        }
    }

    /// 释放内存 DC。
    impl Drop for MemoryDc {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                let _ = unsafe { DeleteDC(self.0) };
            }
        }
    }

    struct Dib {
        dc: MemoryDc,
        bitmap: HBITMAP,
        original: HGDIOBJ,
        bits: *mut u32,
        width: i32,
        height: i32,
        pixels: usize,
    }

    impl Dib {
        /// 创建自上而下、每像素一个 DWORD 的 BGRA DIB 画布。
        /// 参数：`width`/`height` 为物理像素尺寸。
        /// 返回：失败时返回错误文本；像素指针在 `DeleteObject` 前保持有效。
        fn new(width: i32, height: i32) -> Result<Self, String> {
            let pixels = surface_pixels(width, height)?;
            let dc = MemoryDc::new()?;
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    biHeight: -height, // Top-down BGRA, one tightly packed DWORD per pixel.
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    biSizeImage: (pixels * 4) as u32,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            let bitmap =
                unsafe { CreateDIBSection(Some(dc.0), &info, DIB_RGB_COLORS, &mut bits, None, 0) }
                    .map_err(|error| format!("CreateDIBSection: {error}"))?;
            if bits.is_null() {
                let _ = unsafe { DeleteObject(HGDIOBJ(bitmap.0)) };
                return Err("CreateDIBSection returned no pixel storage".into());
            }
            let original = unsafe { SelectObject(dc.0, HGDIOBJ(bitmap.0)) };
            if original.0.is_null() || original.0 as isize == -1 {
                let error = api_error("SelectObject(DIB)");
                let _ = unsafe { DeleteObject(HGDIOBJ(bitmap.0)) };
                return Err(error);
            }
            Ok(Self {
                dc,
                bitmap,
                original,
                bits: bits.cast(),
                width,
                height,
                pixels,
            })
        }

        /// 判断现有画布尺寸是否与请求一致（一致就复用，避免反复重建）。
        fn matches(&self, width: i32, height: i32) -> bool {
            self.width == width && self.height == height
        }

        /// 以只读切片访问像素缓冲。`注意`：仅在同一线程且 GDI 已 flush 后有效。
        fn pixels(&self) -> &[u32] {
            // Valid until DeleteObject, confined to the owner thread. Every GDI
            // write to this DIB is followed by GdiFlush before CPU access.
            unsafe { std::slice::from_raw_parts(self.bits, self.pixels) }
        }

        /// 以可变切片访问像素缓冲，供合成阶段写入。
        fn pixels_mut(&mut self) -> &mut [u32] {
            unsafe { std::slice::from_raw_parts_mut(self.bits, self.pixels) }
        }
    }

    /// 先 flush GDI、还原原对象，再依次释放 DC 与位图。`注意`：位图仍被选中时不能删除。
    /// 先 flush GDI、还原原对象，再依次释放 DC 与位图。`注意`：位图仍被选中时不能删除。
    impl Drop for Dib {
        fn drop(&mut self) {
            unsafe {
                let _ = GdiFlush();
                let _ = SelectObject(self.dc.0, self.original);
                // Release the DC first even if a restore unexpectedly failed;
                // DeleteObject must never be applied to a still-selected bitmap.
                let _ = DeleteDC(self.dc.0);
                self.dc.0 = HDC::default();
                let _ = DeleteObject(HGDIOBJ(self.bitmap.0));
            }
        }
    }

    /// 内嵌 OSD 字体字节（Noto Sans SC 700 子集，1327 glyph / 911 cmap）。
    ///
    /// 生成脚本 `scripts/build-osd-font.py` 保证其标准 name 表记录齐全；缺记录时
    /// `AddFontMemResourceEx` 会返回空句柄且 `GetLastError()` 仍报成功，所以该表是
    /// 字体资产契约的一部分，不是装饰。
    ///
    /// 注意：正式 OSD 走系统字体；该常量只用于测试锁定字体资产契约，不参与运行时绘制。
    #[allow(dead_code)]
    const OSD_FONT_BYTES: &[u8] = include_bytes!("../ui/fonts/nanostat-sans-bold.ttf");
    /// 内嵌 OSD 字体族名，仅用于测试锁定字体资产契约；正式 OSD 不使用该族。
    #[allow(dead_code)]
    const OSD_FONT_FAMILY: &str = "NanoStat Sans Native";
    /// 整条 OSD 只请求一个系统粗体；不要做语言专用字号或单独抬基线。
    const OSD_FONT_WEIGHT: i32 = FW_BOLD.0 as i32;

    /// 把内嵌字体注册到进程级，并缓存 GDI 是否接受它。
    ///
    /// 返回：字体可被 `AddFontMemResourceEx` 正常加载时为 `true`。
    /// 副作用：首次调用会真正注册字体，之后所有调用共享同一结论（`OnceLock` 缓存）。
    /// 注意：`AddFontMemResourceEx` 失败时返回 NULL 句柄，而 `GetLastError()` 可能
    /// 仍报 `ERROR_SUCCESS`，唯一可靠的判据就是句柄本身与写入的字形计数。
    /// 当前仅测试使用本函数，正式 OSD 走系统字体。
    #[allow(dead_code)]
    fn bundled_face_available() -> bool {
        static AVAILABLE: OnceLock<bool> = OnceLock::new();
        *AVAILABLE.get_or_init(|| {
            let bytes = OSD_FONT_BYTES;
            let mut added = 0u32;
            let handle = unsafe {
                AddFontMemResourceEx(
                    bytes.as_ptr().cast(),
                    bytes.len() as u32,
                    None,
                    &mut added as *mut u32,
                )
            };
            !handle.is_invalid() && added > 0
        })
    }

        /// 构造内嵌字体族的 `LOGFONTW`，仅用于测试字体资产契约。
        ///
        /// 参数：`pixels` 为字符单元高度（内部转成负值）。
        /// 返回：族名固定为 `OSD_FONT_FAMILY`、粗体、ClearType 质量的描述。
        /// 注意：正式 OSD 不使用本函数。
        #[allow(dead_code)]
        fn bundled_font_description(pixels: i32) -> LOGFONTW {
        let mut description = LOGFONTW::default();
        description.lfHeight = -pixels.max(1);
        description.lfWeight = OSD_FONT_WEIGHT;
        description.lfCharSet = DEFAULT_CHARSET;
        description.lfOutPrecision = OUT_TT_ONLY_PRECIS;
        description.lfClipPrecision = CLIP_DEFAULT_PRECIS;
        description.lfQuality = CLEARTYPE_QUALITY;
        description.lfPitchAndFamily = DEFAULT_PITCH.0 | FF_DONTCARE.0;
        let units: Vec<u16> = OSD_FONT_FAMILY.encode_utf16().take(31).collect();
        for (slot, unit) in description.lfFaceName.iter_mut().zip(units) {
            *slot = unit;
        }
        description
    }

    /// 构造 OSD 使用的系统 UI 字体描述。
    ///
    /// 参数：`pixels` 为逻辑字高（调用方已按 DPI 缩放）。
    /// 返回：LoadFont 可用的 `LOGFONTW`；读取系统字体失败时返回错误文本。
    ///
    /// 为什么不用 `Microsoft YaHei UI`：它与 `Microsoft YaHei` 不是同一套 GDI
    /// 字形度量。前者在 15px Bold 下圆形数字比大写拉丁字母高 1px，会让 `D3D11`
    /// 在 `FPS` 旁冒头；非 UI 族在同一字号和基线下数字与大写字母墨迹上下沿一致。
    fn system_font_description(pixels: i32) -> Result<LOGFONTW, String> {
        let mut description = osd_font_description(system_message_font()?, pixels);
        let units: Vec<u16> = "Microsoft YaHei".encode_utf16().take(31).collect();
        description.lfFaceName.fill(0);
        for (slot, unit) in description.lfFaceName.iter_mut().zip(units) {
            *slot = unit;
        }
        Ok(description)
    }

    /// 读取 Windows 当前的消息框/UI 字体（`SPI_GETNONCLIENTMETRICS.lfMessageFont`）。
    /// 只取族名与字符集，字高/字重由 `osd_font_description` 统一改写。
    fn system_message_font() -> Result<LOGFONTW, String> {
        let mut metrics = NONCLIENTMETRICSW {
            cbSize: std::mem::size_of::<NONCLIENTMETRICSW>() as u32,
            ..Default::default()
        };
        unsafe {
            SystemParametersInfoW(
                SPI_GETNONCLIENTMETRICS,
                metrics.cbSize,
                Some((&mut metrics as *mut NONCLIENTMETRICSW).cast()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        }
        .map_err(|error| format!("SystemParametersInfoW(SPI_GETNONCLIENTMETRICS): {error}"))?;
        if metrics.lfMessageFont.lfFaceName[0] == 0 {
            return Err("Windows returned an empty default UI font family".into());
        }
        Ok(metrics.lfMessageFont)
    }

    /// 把系统字体的族名/字符集与 OSD 固定的字高字重合成一个 `LOGFONTW`。
    ///
    /// 参数：`system` 来自 `system_message_font`；`pixels` 为逻辑字高（已按 DPI 缩放，
    /// 内部再按负值转成字符单元高度）。
    /// 返回：只保留族名与字符集的描述，斜体/下划线/描边等一律清零。
    ///
    /// 注意：`lfOutPrecision` 固定为 `OUT_TT_ONLY_PRECIS`，避免 GDI 用点阵字体替换
    /// 轮廓字体导致越界裁剪；`lfQuality` 用 ClearType 保证亚像素定位精度，字形仍按
    /// coverage 合成到预乘 alpha 图层。
    fn osd_font_description(mut system: LOGFONTW, pixels: i32) -> LOGFONTW {
        // The monitor configuration is a logical em height, already DPI-scaled
        // by the caller. Keep only the Windows font's family/charset selection.
        system.lfHeight = -pixels.max(1);
        system.lfWidth = 0;
        system.lfEscapement = 0;
        system.lfOrientation = 0;
        system.lfWeight = OSD_FONT_WEIGHT;
        system.lfItalic = 0;
        system.lfUnderline = 0;
        system.lfStrikeOut = 0;
        // 不允许 GDI 用点阵字体替换轮廓字体：点阵字面按像素网格绘制，会裁掉字形溢出边。
        system.lfOutPrecision = OUT_TT_ONLY_PRECIS;
        system.lfClipPrecision = CLIP_DEFAULT_PRECIS;
        // ClearType 只用于精确的亚像素定位；彩色边缘在 alpha 图层中看不出来，也不该出现。
        system.lfQuality = CLEARTYPE_QUALITY;
        system.lfPitchAndFamily = DEFAULT_PITCH.0 | FF_DONTCARE.0;
        system
    }

    /// The NUL-terminated family name stored in a LOGFONTW's face buffer.
    fn face_name(description: &LOGFONTW) -> String {
        let end = description
            .lfFaceName
            .iter()
            .position(|unit| *unit == 0)
            .unwrap_or(description.lfFaceName.len());
        String::from_utf16_lossy(&description.lfFaceName[..end])
    }

    /// GDI 可能返回字体的本地化族名；同一字体的中英文名称不应被误判为替换。
    fn font_faces_equivalent(left: &str, right: &str) -> bool {
        if left.eq_ignore_ascii_case(right) {
            return true;
        }
        let is_yahei = |name: &str| name.eq_ignore_ascii_case("Microsoft YaHei") || name == "微软雅黑";
        let is_yahei_ui = |name: &str| {
            name.eq_ignore_ascii_case("Microsoft YaHei UI") || name == "微软雅黑 UI"
        };
        (is_yahei(left) && is_yahei(right)) || (is_yahei_ui(left) && is_yahei_ui(right))
    }

    struct Font(HFONT, String);

    impl Font {
        /// 创建 OSD 绘制用的 HFONT，并返回（句柄，请求的族名）。
        ///
        /// 参数：`pixels` 为逻辑字高（调用方已按 DPI 缩放）。
        /// 返回：失败时返回 Win32 错误文本；成功时句柄由 `Drop` 释放。
        ///
        /// 注意：此处不再注册内嵌字体，`requested` 恒为系统族（微软雅黑），
        /// 原先“内嵌族被 GDI 替换就回退”的分支永不命中，已移除；将来若重新
        /// 启用内嵌字体，需要同时恢复那条探测。实际绘制族由 `selected_face`
        /// 用 `GetTextFaceW` 回读校验。
        /// 创建分层、置顶、鼠标穿透、不激活的工具窗口。`参数`：`class` 为窗口类，`bounds` 为初始位置，`shared` 为共享状态。`返回`：创建失败时返回错误文本。
        fn new(pixels: i32) -> Result<Self, String> {
            let description = system_font_description(pixels)?;
            let requested = face_name(&description);
            let font = unsafe { CreateFontIndirectW(&description) };
            if font.is_invalid() {
                return Err(api_error("CreateFontIndirectW(Windows default UI font)"));
            }
            Ok(Self(font, requested))
        }

        /// 回读 GDI 实际选中的族名，确认没有被静默替换。
        ///
        /// 参数：`dc` 为已 SelectObject 上本字体句柄的测量 DC。
        /// 返回：与请求族等价时返回实际族名；被替换成其它族时返回错误文本。
        /// 注意：等价判断走 `font_faces_equivalent`，兼容本地化的「微软雅黑」族名。
        fn selected_face(&self, dc: HDC) -> Result<String, String> {
            let mut face = [0u16; 64];
            let copied = unsafe { GetTextFaceW(dc, Some(&mut face)) };
            if copied <= 0 {
                return Err(api_error("GetTextFaceW(Windows default UI font)"));
            }
            let end = face
                .iter()
                .position(|unit| *unit == 0)
                .unwrap_or(face.len());
            let selected = String::from_utf16_lossy(&face[..end]);
            if !font_faces_equivalent(&selected, &self.1) {
                // 系统族被替换说明字体环境异常：直接报错，让诊断字段如实反映，
                // 不静默画成别的族。
                return Err(format!(
                    "GDI substituted Windows default UI font {:?} with {:?}",
                    self.1, selected
                ));
            }
            Ok(selected)
        }
    }

    /// 释放 HFONT，保证测量与绘制过程中创建的字体不会泄漏。
    /// 释放 HFONT，避免测量与绘制过程中的字体泄漏。
    impl Drop for Font {
        fn drop(&mut self) {
            let _ = unsafe { DeleteObject(HGDIOBJ(self.0 .0)) };
        }
    }

    struct Selection {
        dc: HDC,
        previous: HGDIOBJ,
    }

    /// 把字体选进 DC 并记录原对象，`Drop` 时自动还原。
    impl Selection {
        /// 把字体选进测量 DC。`参数`：`dc` 为目标 DC，`font` 为要选入的字体。`返回`：失败时返回错误文本。
        fn font(dc: HDC, font: &Font) -> Result<Self, String> {
            let previous = unsafe { SelectObject(dc, HGDIOBJ(font.0 .0)) };
            if previous.0.is_null() || previous.0 as isize == -1 {
                return Err(api_error("SelectObject(font)"));
            }
            Ok(Self { dc, previous })
        }
    }

    /// 还原 DC 上原来的 GDI 对象。
    /// 还原 DC 上原来的 GDI 对象。
    impl Drop for Selection {
        fn drop(&mut self) {
            let _ = unsafe { SelectObject(self.dc, self.previous) };
        }
    }

    /// 把测量 DC 设成“透明背景 + 白色文字 + 左对齐基线”的字形掩码模式。
    fn prepare_mask_dc(dc: HDC) -> Result<(), String> {
        if unsafe { SetBkMode(dc, TRANSPARENT) } == 0 {
            return Err(api_error("SetBkMode(TRANSPARENT)"));
        }
        if unsafe { SetTextColor(dc, COLORREF(0x00ff_ffff)) }.0 == CLR_INVALID {
            return Err(api_error("SetTextColor(white glyph mask)"));
        }
        if unsafe { SetTextAlign(dc, TA_LEFT | TA_BASELINE) } == u32::MAX {
            return Err(api_error("SetTextAlign"));
        }
        Ok(())
    }

    struct MeasuredSegment {
        wide: Vec<u16>,
        rgb: [u8; 3],
        width: i32,
    }

    struct MeasuredRow {
        segments: Vec<MeasuredSegment>,
        width: i64,
        glyph_height: i32,
    }

    struct RasterInk<'a> {
        pixels: &'a [u32],
        top: usize,
        bottom: usize,
        stride: usize,
        width: usize,
        x: usize,
        rgb: [u8; 3],
    }

    struct RowRaster {
        baseline: i32,
        gap: i32,
        overhang: i32,
    }

    impl RowRaster {
        /// 测量和合成共用同一条掩码路径；两遍复用一块 DIB，不为每段缓存整张位图。
        fn visit_ink(
            &self,
            row: &MeasuredRow,
            mask: &mut Dib,
            available_width: usize,
            cancel: &AtomicBool,
            mut visit: impl FnMut(RasterInk<'_>) -> Result<(), String>,
        ) -> Result<(), String> {
            let stride = mask.width as usize;
            let mut x = self.gap as usize;
            for segment in &row.segments {
                if cancel.load(Ordering::Acquire) {
                    return Err("OSD render cancelled".into());
                }
                if x >= available_width {
                    break;
                }
                let width = (segment.width as usize + self.overhang as usize)
                    .min(stride)
                    .min(available_width - x);
                if !segment.wide.is_empty() && width != 0 {
                    for scanline in mask.pixels_mut().chunks_exact_mut(stride) {
                        scanline[..width].fill(0);
                    }
                    check_bool(
                        unsafe { TextOutW(mask.dc.0, 0, self.baseline, &segment.wide) },
                        "TextOutW(glyph mask)",
                    )?;
                    check_bool(unsafe { GdiFlush() }, "GdiFlush(glyph mask before CPU read)")?;
                    let pixels = mask.pixels();
                    if let Some((top, bottom)) = glyph_ink_rows(pixels, stride, width) {
                        visit(RasterInk { pixels, top, bottom, stride, width, x, rgb: segment.rgb })?;
                    }
                }
                x = x.saturating_add(segment.width as usize + self.gap as usize);
            }
            Ok(())
        }

        fn ink_height(
            &self,
            row: &MeasuredRow,
            mask: &mut Dib,
            available_width: usize,
            cancel: &AtomicBool,
        ) -> Result<i32, String> {
            let mut height = 0;
            self.visit_ink(row, mask, available_width, cancel, |glyph| {
                height = height.max((glyph.bottom - glyph.top) as i32);
                Ok(())
            })?;
            Ok(height)
        }

        /// 同一行共享墨迹中轴，不强行把高矮不同的字缩到同样大小。
        fn draw(
            &self,
            row: &MeasuredRow,
            height: i32,
            row_y: i64,
            mask: &mut Dib,
            output: &mut Dib,
            cancel: &AtomicBool,
        ) -> Result<(), String> {
            let output_width = output.width as usize;
            self.visit_ink(row, mask, output_width, cancel, |glyph| {
                let RasterInk { pixels, top, bottom, stride, width, x, rgb } = glyph;
                let ink = centered_ink_rows(height, top, bottom)?;
                let source_rows = &pixels[ink.source_y * stride..][..ink.height * stride];
                let source_row = |y: usize| -> &[u32] {
                    source_rows.get(y * stride..(y + 1) * stride).unwrap_or(&[])
                };
                let dest_top = row_y + ink.line_y as i64;
                let clipped_top = (-dest_top).max(0) as usize;
                let row_count = (ink.height + usize::from(ink.half_pixel)).saturating_sub(clipped_top);
                for (y, dest) in output
                    .pixels_mut()
                    .chunks_exact_mut(output_width)
                    .skip(dest_top.max(0) as usize)
                    .take(row_count)
                    .enumerate()
                {
                    let y = y + clipped_top;
                    let current = source_row(y);
                    let previous = if ink.half_pixel && y > 0 { source_row(y - 1) } else { &[] };
                    for (col, pixel) in dest[x..x + width].iter_mut().enumerate() {
                        let coverage = current.get(col).copied().map_or(0, mask_coverage);
                        let coverage = if ink.half_pixel {
                            let prev = previous.get(col).copied().map_or(0, mask_coverage);
                            (u16::from(coverage) + u16::from(prev)).div_ceil(2) as u8
                        } else {
                            coverage
                        };
                        if coverage != 0 {
                            *pixel = composite_glyph(*pixel, rgb, coverage);
                        }
                    }
                }
                Ok(())
            })
        }
    }

    struct PreparedFont {
        handle: Font,
        metrics: TEXTMETRICW,
        face: String,
        pixels: i32,
    }

    impl PreparedFont {
        fn new(dc: HDC, pixels: i32) -> Result<Self, String> {
            let handle = Font::new(pixels)?;
            let _selection = Selection::font(dc, &handle)?;
            let mut metrics = TEXTMETRICW::default();
            check_bool(unsafe { GetTextMetricsW(dc, &mut metrics) }, "GetTextMetricsW")?;
            if metrics.tmHeight <= 0 {
                return Err("GDI returned an invalid font height".into());
            }
            let face = handle.selected_face(dc)?;
            Ok(Self { handle, metrics, face, pixels })
        }
    }

    /// Only a successful draw may be reused. The last requested frame is already stored by the worker.
    struct Presented {
        bounds: MonitorBounds,
        dpi: u32,
        placement: Placement,
    }

    struct RenderResources {
        measure: MemoryDc,
        font: Option<PreparedFont>,
        output: Option<Dib>,
        mask: Option<Dib>,
        monitor: MonitorBounds,
        presented: Option<Presented>,
    }

    impl RenderResources {
        /// 创建分层、置顶、鼠标穿透、不激活的工具窗口。`参数`：`class` 为窗口类，`bounds` 为初始位置，`shared` 为共享状态。`返回`：创建失败时返回错误文本。
        fn new(monitor: MonitorBounds) -> Result<Self, String> {
            Ok(Self {
                measure: MemoryDc::new()?,
                font: None,
                output: None,
                mask: None,
                monitor,
                presented: None,
            })
        }

        /// 把浮层缩成 1×1 并标记为不可见（空帧时调用）。`注意`：不销毁窗口，下次更新可复用。
        fn hide(&mut self, hwnd: HWND, shared: &Shared) -> Result<(), String> {
            self.presented = None;
            unsafe {
                SetWindowPos(
                    hwnd,
                    None,
                    0,
                    0,
                    1,
                    1,
                    SWP_HIDEWINDOW | SWP_NOMOVE | SWP_NOACTIVATE | SWP_NOZORDER,
                )
            }
            .map_err(|error| format!("SetWindowPos(hide own OSD): {error}"))?;
            self.output = None;
            self.mask = None;
            let mut diagnostics = lock(&shared.diagnostics);
            diagnostics.visible = false;
            diagnostics.width = 1;
            diagnostics.height = 1;
            diagnostics.content_width = 0;
            diagnostics.content_height = 0;
            diagnostics.rows_rendered = 0;
            diagnostics.clipped = false;
            diagnostics.allocated_bitmap_bytes = 0;
            Ok(())
        }

        /// 测量并排版所有行，产出可直接合成的结果。`参数`：`frame` 为内容帧，`metrics` 为字体度量，`gap` 为逻辑间距。`返回`：排版结果；数据非法时返回错误。
        fn measure_rows(
            &self,
            frame: &OsdFrame,
            metrics: TEXTMETRICW,
            gap: i32,
            bounds: MonitorBounds,
        ) -> Result<Vec<MeasuredRow>, String> {
            let (width, _) = bounds.dimensions()?;
            let available_width = available_row_width(width, gap)?;
            let mut rows = Vec::new();
            for (row_index, row) in frame.rows.iter().enumerate() {
                if row_is_empty(row) {
                    continue;
                }
                let starts = frame
                    .block_starts
                    .get(row_index)
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);
                let mut segments = Vec::new();
                let mut glyph_height = metrics.tmHeight + metrics.tmExternalLeading.max(0);
                for segment in row {
                    let wide: Vec<u16> = segment.text.encode_utf16().collect();
                    let mut size = SIZE::default();
                    if !wide.is_empty() {
                        check_bool(
                            unsafe { GetTextExtentPoint32W(self.measure.0, &wide, &mut size) },
                            "GetTextExtentPoint32W",
                        )?;
                        if size.cx < 0 || size.cy <= 0 {
                            return Err("GDI returned an invalid text extent".into());
                        }
                        glyph_height = glyph_height.max(size.cy);
                    }
                    segments.push(MeasuredSegment {
                        wide,
                        rgb: segment.color,
                        width: size.cx,
                    });
                }
                let widths: Vec<i32> = segments.iter().map(|segment| segment.width).collect();
                let ranges = wrapped_segment_ranges(&widths, starts, available_width, gap)?;
                let mut segments = segments.into_iter();
                for range in ranges {
                    let width = measured_row_width(&widths[range.clone()], gap)?;
                    rows.push(MeasuredRow {
                        segments: segments.by_ref().take(range.len()).collect(),
                        width,
                        glyph_height,
                    });
                }
            }
            Ok(rows)
        }

        /// 把一帧完整绘制到分层窗口。`参数`：`hwnd` 为浮层窗口，`request` 为待绘帧，`shared` 为共享状态。`返回`：任一步失败返回错误文本。`副作用`：写入 DIB、更新分层窗口位置与内容、刷新诊断计数。
        fn render(
            &mut self,
            hwnd: HWND,
            request: &Request,
            previous: Option<&Request>,
            shared: &Shared,
        ) -> Result<(), String> {
            if !request.config.enabled || frame_is_empty(&request.frame) {
                return self.hide(hwnd, shared);
            }
            let monitor = overlay_monitor(request.config.anchor)?;
            let bounds = anchor_bounds(request.config.anchor, monitor);
            if monitor != self.monitor {
                // Query DPI on the target display, not the overlay's old one.
                unsafe {
                    SetWindowPos(
                        hwnd,
                        None,
                        monitor.left,
                        monitor.top,
                        1,
                        1,
                        SWP_HIDEWINDOW | SWP_NOACTIVATE | SWP_NOZORDER,
                    )
                }
                .map_err(|error| format!("SetWindowPos(new primary monitor): {error}"))?;
                self.monitor = monitor;
            }
            let dpi = unsafe { GetDpiForWindow(hwnd) };
            // 游戏/诊断贴靠目标顶部；桌面、软件与应用在目标区域内留出边距悬浮，不贴边。
            let placement_bounds = if request.config.docked {
                bounds
            } else {
                floating_bounds(bounds, dpi)?
            };
            if let Some(presented) = self.presented.as_ref().filter(|cache| {
                cache.bounds == placement_bounds && cache.dpi == dpi
                    && previous.is_some_and(|last| last.config == request.config && last.frame == request.frame)
            }) {
                let p = presented.placement;
                let mut rect = RECT::default();
                if unsafe { IsWindowVisible(hwnd) }.as_bool()
                    && unsafe { GetWindowRect(hwnd, &mut rect) }.is_ok()
                    && (rect.left, rect.top, rect.right, rect.bottom) == (p.x, p.y, p.x + p.width, p.y + p.height)
                {
                    // Keep the existing topmost ordering contract, but don't rebuild or upload the same pixels.
                    return unsafe {
                        SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0,
                            SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW | SWP_NOACTIVATE)
                    }.map_err(|error| format!("SetWindowPos(reuse OSD): {error}"));
                }
            }
            self.presented = None;
            let pixels = scale_logical(u32::from(request.config.font_size), dpi)?.max(1);
            let gap = scale_logical(u32::from(request.config.gap), dpi)?;
            if self.font.as_ref().is_none_or(|font| font.pixels != pixels) {
                self.font = Some(PreparedFont::new(self.measure.0, pixels)?);
            }
            let font = self.font.as_ref().ok_or_else(|| "OSD font is absent".to_string())?;
            let measure_selection = Selection::font(self.measure.0, &font.handle)?;
            let metrics = font.metrics;
            let font_face = &font.face;
            if std::env::var_os("NANOSTAT_OSD_DEBUG").is_some() {
                static DUMPED: std::sync::OnceLock<()> = std::sync::OnceLock::new();
                DUMPED.get_or_init(|| {
                    let report = format!(
                        "font_pixels={pixels} requested_weight={OSD_FONT_WEIGHT} actual_weight={} \
                         height={} ascent={} face={font_face}\n",
                        metrics.tmWeight, metrics.tmHeight, metrics.tmAscent
                    );
                    let _ = std::fs::write(
                        std::env::temp_dir().join("nanostat-osd-debug.txt"),
                        report,
                    );
                });
            }
            let rows = self.measure_rows(&request.frame, metrics, gap, bounds)?;
            drop(measure_selection);
            let overhang = metrics.tmOverhang.max(0);
            let canvas_width = bounds.dimensions()?.0 as i32;
            // 测量时保留完整的 GDI 掩码；面板只用实际绘出的像素高度。
            let mask_height = rows.iter().map(|row| row.glyph_height).max().unwrap_or(1);
            let mask_width = rows
                .iter()
                .flat_map(|row| &row.segments)
                .map(|segment| segment.width.saturating_add(overhang))
                .max()
                .unwrap_or(1)
                .clamp(1, canvas_width);
            if !self
                .mask
                .as_ref()
                .is_some_and(|surface| surface.matches(mask_width, mask_height))
            {
                self.mask = Some(Dib::new(mask_width, mask_height)?);
            }
            let mask = self
                .mask
                .as_mut()
                .ok_or_else(|| "OSD glyph mask DIB is absent".to_string())?;
            let mask_selection = Selection::font(mask.dc.0, &font.handle)?;
            prepare_mask_dc(mask.dc.0)?;
            let raster = RowRaster { baseline: metrics.tmAscent, gap, overhang };
            let mut visible_rows = Vec::with_capacity(rows.len());
            let mut widths = Vec::with_capacity(rows.len());
            let mut heights = Vec::with_capacity(rows.len());
            for row in &rows {
                let height = raster.ink_height(row, mask, canvas_width as usize, &shared.cancel)?;
                if height != 0 {
                    visible_rows.push(row);
                    widths.push(row.width);
                    heights.push(height);
                }
            }
            let Some((content_width, content_height)) =
                measured_block_size(&widths, &heights, gap, overhang)?
            else {
                drop(mask_selection);
                return self.hide(hwnd, shared);
            };
            let placement = place_overlay(placement_bounds, content_width, content_height, request.config.position)?;
            surface_pixels(placement.width, placement.height)?;
            if !self
                .output
                .as_ref()
                .is_some_and(|surface| surface.matches(placement.width, placement.height))
            {
                self.output = Some(Dib::new(placement.width, placement.height)?);
            }
            let output = self
                .output
                .as_mut()
                .ok_or_else(|| "OSD output DIB is absent".to_string())?;
            let alpha = background_alpha(request.config.opacity);
            for chunk in output.pixels_mut().chunks_mut(16_384) {
                if shared.cancel.load(Ordering::Acquire) {
                    return Err("OSD render cancelled".into());
                }
                chunk.fill(u32::from(alpha) << 24);
            }
            let mut row_y = first_row_y(content_height, placement.height, request.config.position);
            for (row, height) in visible_rows.iter().copied().zip(heights) {
                if row_y >= i64::from(output.height) {
                    break;
                }
                if row_y + i64::from(height) > 0 {
                    raster.draw(row, height, row_y, mask, output, &shared.cancel)?;
                }
                row_y += i64::from(height) + i64::from(gap);
            }
            // Glyphs now touch the top/bottom, so round only within horizontal padding.
            let radius = if placement.clipped { 0 } else { scale_logical(3, dpi)?.min(gap) };
            apply_rounded_corners(output.pixels_mut(), placement.width, placement.height, radius);
            let destination = POINT {
                x: placement.x,
                y: placement.y,
            };
            let size = SIZE {
                cx: placement.width,
                cy: placement.height,
            };
            let source = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255, // Never apply background opacity here.
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let was_visible = unsafe { IsWindowVisible(hwnd) }.as_bool();
            let foreground_before = if !was_visible {
                Some(unsafe { GetForegroundWindow() }.0 as isize)
            } else {
                None
            };
            unsafe {
                UpdateLayeredWindow(
                    hwnd,
                    None,
                    Some(&destination),
                    Some(&size),
                    Some(output.dc.0),
                    Some(&source),
                    COLORREF(0),
                    Some(&blend),
                    ULW_ALPHA,
                )
            }
            .map_err(|error| format!("UpdateLayeredWindow: {error}"))?;
            unsafe {
                SetWindowPos(
                    hwnd,
                    Some(HWND_TOPMOST),
                    placement.x,
                    placement.y,
                    placement.width,
                    placement.height,
                    SWP_SHOWWINDOW | SWP_NOACTIVATE,
                )
            }
            .map_err(|error| format!("SetWindowPos(show topmost without activation): {error}"))?;
            let foreground_after = if !was_visible {
                Some(unsafe { GetForegroundWindow() }.0 as isize)
            } else {
                None
            };
            let ex_style = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32;
            let mut diagnostics = lock(&shared.diagnostics);
            diagnostics.hwnd = hwnd.0 as isize;
            diagnostics.visible = unsafe { IsWindowVisible(hwnd) }.as_bool();
            diagnostics.dpi = dpi;
            diagnostics.x = placement.x;
            diagnostics.y = placement.y;
            diagnostics.width = placement.width;
            diagnostics.height = placement.height;
            diagnostics.monitor_bounds = monitor.array();
            diagnostics.content_width = content_width.min(i64::from(i32::MAX)) as i32;
            diagnostics.content_height = content_height.min(i64::from(i32::MAX)) as i32;
            diagnostics.clipped = placement.clipped;
            diagnostics.font_pixels = pixels;
            diagnostics.font_face.clone_from(font_face);
            diagnostics.background_alpha = alpha;
            diagnostics.ex_style = ex_style;
            diagnostics.topmost = ex_style & WS_EX_TOPMOST.0 != 0;
            diagnostics.mouse_passthrough = ex_style & WS_EX_TRANSPARENT.0 != 0;
            diagnostics.no_activate = ex_style & WS_EX_NOACTIVATE.0 != 0;
            diagnostics.rows_rendered = visible_rows.len();
            diagnostics.drawn_frames = diagnostics.drawn_frames.saturating_add(1);
            diagnostics.allocated_bitmap_bytes = (output.pixels + mask.pixels) * 4;
            if let (Some(before), Some(after)) = (foreground_before, foreground_after) {
                diagnostics.foreground_before_show = Some(before);
                diagnostics.foreground_after_show = Some(after);
                diagnostics.foreground_unchanged_on_last_show = Some(before == after);
            }
            self.presented = Some(Presented { bounds, dpi, placement });
            Ok(())
        }
    }

    /// 在工作线程里处理一条更新请求（空帧则隐藏）。
    fn process_request(
        resources: &mut RenderResources,
        hwnd: HWND,
        request: &Request,
        previous: Option<&Request>,
        shared: &Shared,
    ) {
        let result = resources.render(hwnd, request, previous, shared);
        if shared.cancel.load(Ordering::Acquire) {
            return;
        }
        let error = match result {
            Ok(()) => None,
            Err(error) => {
                // Do not leave misleading stale telemetry visible on a drawing
                // error. Invalid producer data was already rejected synchronously.
                Some(match resources.hide(hwnd, shared) {
                    Ok(()) => error,
                    Err(hide) => format!("{error}; {hide}"),
                })
            }
        };
        let mut diagnostics = lock(&shared.diagnostics);
        diagnostics.processed_sequence = diagnostics.processed_sequence.max(request.sequence);
        diagnostics.last_error = error;
        shared.changed.notify_all();
    }

    /// OSD 工作线程主循环：抽消息、处理更新、维护可见性与诊断。`注意`：所有 GDI 与窗口操作都在本线程完成。
    fn worker_main(
        shared: &Shared,
        notifications: Receiver<()>,
        ready: &SyncSender<Result<(), String>>,
    ) -> Result<(), String> {
        // Force message-queue creation before publishing the exact thread ID, so
        // startup cancellation can use PostThreadMessageW safely.
        let mut message = MSG::default();
        let _ = unsafe { PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE) };
        let thread_id = unsafe { GetCurrentThreadId() };
        lock(&shared.gate).thread_id = thread_id;
        {
            let mut diagnostics = lock(&shared.diagnostics);
            diagnostics.worker_thread_id = thread_id;
            diagnostics.worker_running = true;
        }
        if shared.cancel.load(Ordering::Acquire) {
            return Ok(());
        }
        let dpi_context = DpiContextGuard::new()?; // This thread only, never Slint's process context.
        let monitor = primary_monitor()?;
        let class = WindowClass::new(thread_id)?;
        let window = OwnedWindow::new(&class, monitor, shared)?;
        let mut resources = RenderResources::new(monitor)?;
        let dpi = unsafe { GetDpiForWindow(window.hwnd) };
        if dpi == 0 {
            return Err(api_error("GetDpiForWindow(new OSD HWND)"));
        }
        {
            let mut mailbox = lock(&shared.gate);
            if shared.cancel.load(Ordering::Acquire) {
                return Ok(());
            }
            mailbox.hwnd = window.hwnd.0 as isize;
            mailbox.accepting = true;
            let ex_style = unsafe { GetWindowLongW(window.hwnd, GWL_EXSTYLE) } as u32;
            let mut diagnostics = lock(&shared.diagnostics);
            diagnostics.hwnd = mailbox.hwnd;
            diagnostics.dpi = dpi;
            diagnostics.width = 1;
            diagnostics.height = 1;
            diagnostics.x = monitor.left;
            diagnostics.y = monitor.top;
            diagnostics.monitor_bounds = monitor.array();
            diagnostics.ex_style = ex_style;
            diagnostics.topmost = ex_style & WS_EX_TOPMOST.0 != 0;
            diagnostics.mouse_passthrough = ex_style & WS_EX_TRANSPARENT.0 != 0;
            diagnostics.no_activate = ex_style & WS_EX_NOACTIVATE.0 != 0;
            diagnostics.per_monitor_v2 = dpi_context.v2;
        }
        let _ = ready.try_send(Ok(()));
        let mut last: Option<Request> = None;
        loop {
            if shared.cancel.load(Ordering::Acquire) {
                break;
            }
            // This is a blocking message pump, not a PeekMessage/sleep/busy loop.
            let status = unsafe { GetMessageW(&mut message, None, 0, 0) }.0;
            if status == -1 {
                return Err(api_error("GetMessageW(OSD thread)"));
            }
            if status == 0 || shared.cancel.load(Ordering::Acquire) {
                break;
            }
            if message.hwnd == window.hwnd {
                match message.message {
                    MSG_STOP => break,
                    MSG_UPDATE => {
                        let pending = {
                            let mut mailbox = lock(&shared.gate);
                            let _ = notifications.try_recv();
                            mailbox.wake_posted = false;
                            mailbox.pending.take()
                        };
                        if let Some(request) = pending {
                            process_request(&mut resources, window.hwnd, &request, last.as_ref(), shared);
                            last = Some(request);
                        }
                        continue;
                    }
                    MSG_REFRESH => {
                        // Re-query the Windows default font after settings/DPI changes.
                        // The font was deselected at the end of the previous render.
                        resources.font = None;
                        if let Some(request) = &last {
                            // Resize/rebuild DIBs and re-query DPI if necessary.
                            // Pass no previous frame: this path must redraw, not reuse.
                            process_request(&mut resources, window.hwnd, request, None, shared);
                        }
                        continue;
                    }
                    _ => {}
                }
            }
            unsafe {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
        // Reverse destruction order: DIBs/font/DCs -> own HWND -> own class ->
        // previous DPI context. No foreign process/window is ever destroyed.
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// Run manually on an interactive desktop; uses real GDI and a layered HWND.
        #[test]
        #[ignore = "manual OSD performance benchmark"]
        fn perf_overlay_updates() {
            let mut overlay = NativeOverlay::new().unwrap();
            let sender = overlay.sender();
            let config = OverlayConfig { enabled: true, font_size: 13, gap: 5, ..Default::default() };
            let make_frame = |fps: &str| OsdFrame {
                rows: vec![["渲染模式", "D3D11", "FPS", fps, "帧生成类型", "Intel XeSS-FG", "CPU", "61°C", "4177 MHz", "23%", "30W", "GPU", "53°C", "795 MHz", "40%", "24W", "内存", "17.0G/31.8G", "显存", "1.8G/8.0G"]
                    .into_iter().enumerate()
                    .map(|(i, text)| OsdSegment { text: text.into(), color: if i % 2 == 0 { [255; 3] } else { [68, 165, 252] } })
                    .collect()],
                ..Default::default()
            };
            let frames = [make_frame("116"), make_frame("117")];
            let update = |frame: &OsdFrame| {
                sender.update(frame.clone(), config.clone()).unwrap();
                overlay.wait_for_idle(Duration::from_secs(2)).unwrap();
            };
            for trial in 0..3 {
                for alternating in [false, true] {
                    for i in 0..12 {
                        update(&frames[usize::from(alternating) * (i % 2)]);
                    }
                    let before = overlay.diagnostics();
                    let mut timings = Vec::with_capacity(160);
                    for i in 0..160 {
                        let start = Instant::now();
                        update(&frames[usize::from(alternating) * (i % 2)]);
                        timings.push(start.elapsed().as_nanos());
                    }
                    timings.sort_unstable();
                    let after = overlay.diagnostics();
                    assert!(after.visible);
                    assert_eq!(after.processed_sequence - before.processed_sequence, 160);
                    println!("PERF_OSD trial={trial} alternating={alternating} frames={} p50_ns={} p95_ns={} width={} height={} dpi={}",
                        after.drawn_frames - before.drawn_frames, timings[79], timings[151], after.width, after.height, after.dpi);
                }
            }
            overlay.shutdown().unwrap();
        }

        #[test]
        /// 验证内嵌字体能通过 AddFontMemResourceEx 注册，且生成的描述族名与字高正确。
        fn bundled_osd_face_is_registered_for_the_whole_process() {
            // The portable OSD declares 'NanoStat Sans'; the native overlay must paint
            // the same family. Registration is process-wide and idempotent, so every OSD
            // start after the first shares this verdict instead of re-adding the bytes.
            assert!(
                bundled_face_available(),
                "the bundled OSD face must load through AddFontMemResourceEx"
            );
            let description = bundled_font_description(15);
            let end = description
                .lfFaceName
                .iter()
                .position(|unit| *unit == 0)
                .unwrap_or(description.lfFaceName.len());
            assert_eq!(
                String::from_utf16_lossy(&description.lfFaceName[..end]),
                OSD_FONT_FAMILY
            );
            assert_eq!(description.lfHeight, -15);
            assert_eq!(description.lfWeight, OSD_FONT_WEIGHT);
            assert_eq!(description.lfQuality, CLEARTYPE_QUALITY);
        }


        #[test]
        /// 系统字体派生只改字高/字重，族名与字符集保持不变。
        fn system_font_derivation_keeps_family_charset_and_configured_em() {
            let mut system = LOGFONTW::default();
            for (target, unit) in system
                .lfFaceName
                .iter_mut()
                .zip("Test UI Family".encode_utf16())
            {
                *target = unit;
            }
            system.lfCharSet = DEFAULT_CHARSET;
            system.lfHeight = -12;
            system.lfWidth = 8;
            system.lfWeight = 400;
            system.lfItalic = 1;
            system.lfUnderline = 1;
            system.lfStrikeOut = 1;
            system.lfEscapement = 30;
            system.lfOrientation = 40;
            let derived = osd_font_description(system, 18);
            assert_eq!(derived.lfFaceName, system.lfFaceName);
            assert_eq!(derived.lfCharSet, system.lfCharSet);
            assert_eq!(derived.lfHeight, -18);
            assert_eq!(derived.lfWidth, 0);
            assert_eq!(derived.lfWeight, OSD_FONT_WEIGHT);
            assert_eq!(
                (derived.lfItalic, derived.lfUnderline, derived.lfStrikeOut),
                (0, 0, 0)
            );
            assert_eq!((derived.lfEscapement, derived.lfOrientation), (0, 0));
            assert_eq!(derived.lfQuality, CLEARTYPE_QUALITY);
            assert_eq!(osd_font_description(system, 0).lfHeight, -1);
        }

        /// Exercises real GDI font selection without creating an HWND or sending input.
        #[test]
        fn default_native_font_selects_without_embedded_registration() {
            let font = Font::new(18).expect("native OSD font");
            let dc = MemoryDc::new().expect("memory font DC");
            let selection = Selection::font(dc.0, &font).expect("select native OSD font");
            assert!(font_faces_equivalent(
                &font.selected_face(dc.0).expect("actual native font face"),
                &font.1
            ));
            let mut metrics = TEXTMETRICW::default();
            check_bool(
                unsafe { GetTextMetricsW(dc.0, &mut metrics) },
                "GetTextMetricsW",
            )
            .unwrap();
            assert!(metrics.tmHeight > 0);
            drop(selection);
        }

        #[test]
        /// 同一行所有分段必须用同一个系统粗体 HFONT 测量宽度。
        fn mixed_osd_widths_are_measured_with_one_system_bold_font() {
            let font = Font::new(18).unwrap();
            let resources = RenderResources::new(MonitorBounds {
                left: 0, top: 0, right: 1920, bottom: 1080,
            }).unwrap();
            let dc = resources.measure.0;
            let _selection = Selection::font(dc, &font).unwrap();
            let mut metrics = TEXTMETRICW::default();
            check_bool(unsafe { GetTextMetricsW(dc, &mut metrics) }, "font metrics").unwrap();
            if font.1.eq_ignore_ascii_case("Microsoft YaHei UI") {
                assert_eq!(metrics.tmWeight, FW_BOLD.0 as i32);
            }
            let frame = OsdFrame {
                rows: vec![["内存", "D3D11", "CPU", "集显功耗"].into_iter().map(|text| OsdSegment {
                    text: text.into(), color: [255; 3],
                }).collect()],
                block_starts: vec![vec![0, 2, 3]],
            };
            let rows = resources.measure_rows(&frame, metrics, 5, resources.monitor).unwrap();
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].segments.len(), 4);
            // Every segment is measured against the same selected bold HFONT.
            for (index, segment) in rows[0].segments.iter().enumerate() {
                let mut size = SIZE::default();
                check_bool(unsafe { GetTextExtentPoint32W(dc, &segment.wide, &mut size) }, "reference extent").unwrap();
                assert_eq!(
                    segment.width, size.cx,
                    "segment {index} ({:?}) width must match the font it is drawn with",
                    String::from_utf16_lossy(&segment.wide)
                );
            }
        }

        /// 看最终 GDI 合成后的像素，而不是比较字体基线或要求所有字段等高。
        #[test]
        fn mixed_fields_are_centered_and_ink_touches_both_panel_edges() {
            let texts = ["渲染模式", "D3D11", "FPS", "116", "CPU", "61°C", "4177 MHz", "内存", "17.0G/31.8G"];
            let frame = OsdFrame {
                rows: vec![texts
                    .into_iter()
                    .map(|text| OsdSegment { text: text.into(), color: [255; 3] })
                    .collect()],
                ..Default::default()
            };
            let mut saw_different_heights = false;
            for dpi in [96, 120, 144, 192] {
                for size in 10..=MAX_FONT_SIZE {
                    let font = Font::new(scale_logical(u32::from(size), dpi).unwrap()).unwrap();
                    let resources = RenderResources::new(MonitorBounds {
                        left: 0, top: 0, right: 4096, bottom: 2160,
                    }).unwrap();
                    let _measure = Selection::font(resources.measure.0, &font).unwrap();
                    let mut metrics = TEXTMETRICW::default();
                    check_bool(unsafe { GetTextMetricsW(resources.measure.0, &mut metrics) }, "metrics").unwrap();
                    let raster = RowRaster {
                        baseline: metrics.tmAscent,
                        gap: 5,
                        overhang: metrics.tmOverhang.max(0),
                    };
                    let rows = resources.measure_rows(&frame, metrics, raster.gap, resources.monitor).unwrap();
                    assert_eq!(rows.len(), 1);
                    let row = &rows[0];
                    let width = row.width as i32 + 2 * raster.gap + raster.overhang;
                    let mask_width = row.segments.iter().map(|s| s.width).max().unwrap() + raster.overhang;
                    let mut scratch = Dib::new(mask_width, row.glyph_height).unwrap();
                    let _selected = Selection::font(scratch.dc.0, &font).unwrap();
                    prepare_mask_dc(scratch.dc.0).unwrap();
                    let cancel = AtomicBool::new(false);
                    let stride = width as usize;
                    let row_height = raster.ink_height(row, &mut scratch, stride, &cancel).unwrap();
                    let mut output = Dib::new(width, row_height).unwrap();
                    output.pixels_mut().fill(0xB300_0000); // Visible black background.
                    raster.draw(row, row_height, 0, &mut scratch, &mut output, &cancel).unwrap();
                    apply_rounded_corners(output.pixels_mut(), width, row_height, raster.gap.min(3));
                    assert_eq!(
                        glyph_ink_rows(output.pixels(), stride, stride),
                        Some((0, row_height as usize)),
                        "background has no blank rows above or below the letters; {size}px @ {dpi} DPI"
                    );
                    let mut x = raster.gap as usize;
                    let mut first_height = None;
                    for (text, segment) in texts.into_iter().zip(&row.segments) {
                        let field_width = (segment.width + raster.overhang) as usize;
                        let ink: Vec<_> = output.pixels().chunks_exact(stride).enumerate()
                            .filter_map(|(y, row)| row[x..x + field_width].iter().any(|p| mask_coverage(*p) != 0).then_some(y))
                            .collect();
                        let top = *ink.first().expect("field must be visible");
                        let bottom = ink.last().unwrap() + 1;
                        assert_eq!(top + bottom, row_height as usize, "{text}, {size}px @ {dpi} DPI");
                        let height = bottom - top;
                        saw_different_heights |= *first_height.get_or_insert(height) != height;
                        x += segment.width as usize + raster.gap as usize;
                    }
                }
            }
            assert!(saw_different_heights, "centering must not resize glyphs to the same height");
        }

        /// `D3D11` 必须与 `FPS`/`CPU` 共用完全相同的墨迹上下沿。
        ///
        /// 在未经逐段居中处理的 GDI 掩码上检查字体族和 15px 的原始字形度量。
        #[test]
        fn digit_runs_match_upper_case_runs_in_one_font() {
            let font = Font::new(15).unwrap();
            let resources =
                RenderResources::new(MonitorBounds { left: 0, top: 0, right: 4096, bottom: 2160 }).unwrap();
            let _measure = Selection::font(resources.measure.0, &font).unwrap();
            assert!(font_faces_equivalent(
                &font.selected_face(resources.measure.0).unwrap(),
                "Microsoft YaHei"
            ));
            let mut metrics = TEXTMETRICW::default();
            check_bool(unsafe { GetTextMetricsW(resources.measure.0, &mut metrics) }, "metrics").unwrap();
            let ink = |text: &str| -> (usize, usize) {
                let wide: Vec<u16> = text.encode_utf16().collect();
                let scratch = Dib::new(240, metrics.tmHeight + 12).unwrap();
                let _selected = Selection::font(scratch.dc.0, &font).unwrap();
                prepare_mask_dc(scratch.dc.0).unwrap();
                check_bool(unsafe { TextOutW(scratch.dc.0, 0, metrics.tmAscent, &wide) }, "probe draw").unwrap();
                check_bool(unsafe { GdiFlush() }, "probe flush").unwrap();
                let width = scratch.width as usize;
                glyph_ink_rows(scratch.pixels(), width, width).unwrap()
            };
            let letters = ["FPS", "CPU", "GPU"];
            let digits = ["D3D9", "D3D11", "D3D12"];
            let expected = ink(letters[0]);
            for text in letters.iter().chain(digits.iter()) {
                let actual = ink(text);
                assert_eq!(actual, expected, "{text} must share the exact cap-height ink bounds");
                if std::env::var_os("NANOSTAT_OSD_DEBUG").is_some() {
                    println!("{text:<8} top={:>2} bottom={:>2} height={:>2}", actual.0, actual.1, actual.1 - actual.0 + 1);
                }
            }
        }

        /// 发送器必须可克隆、可跨线程；关闭后必须拒绝更新。
        #[test]
        fn sender_is_clone_send_sync_and_closed_sender_rejects_updates() {
            /// 编译期断言：`T` 同时满足 `Send + Sync + Clone`。
            fn send_sync<T: Send + Sync + Clone>() {}
            send_sync::<OverlaySender>();
            let (wake, _notifications) = mpsc::sync_channel(1);
            let sender = OverlaySender {
                shared: Arc::new(Shared {
                    gate: Mutex::new(Mailbox::default()),
                    diagnostics: Mutex::new(OverlayDiagnostics::default()),
                    changed: Condvar::new(),
                    cancel: AtomicBool::new(false),
                    wake,
                }),
            };
            assert!(sender
                .update(OsdFrame::default(), OverlayConfig::default())
                .is_err());
        }

        /// Creates only this test process's overlay and sends no user input.
        /// Run explicitly in a quiet interactive Windows desktop; normal cargo
        /// test never shows an HWND. Text below is a labelled test fixture, not
        /// fabricated hardware telemetry or application demonstration data.
        #[test]
        #[ignore = "explicit no-input Win32 lifecycle smoke; creates own compact OSD HWND"]
        fn no_input_native_lifecycle_smoke() {
            let foreground_at_start = unsafe { GetForegroundWindow() }.0 as isize;
            let mut overlay = NativeOverlay::new().expect("native OSD creation");
            let sender = overlay.sender();
            let initial = overlay.verify_no_input().expect("hidden HWND probe");
            assert!(!initial.visible);
            assert!(
                initial.layered
                    && initial.topmost
                    && initial.mouse_passthrough
                    && initial.no_activate
                    && initial.tool_window
            );
            assert_eq!(initial.hittest, HTTRANSPARENT as isize);
            assert!(initial.foreground_unchanged);
            let frame = OsdFrame {
                rows: vec![vec![OsdSegment {
                    text: "原生 OSD 中文自检".into(),
                    color: [0x38, 0xff, 0x98],
                }]],
                ..Default::default()
            };
            let mut config = OverlayConfig {
                enabled: true,
                gap: 0,
                ..Default::default()
            };
            for position in [
                OverlayPosition::TopCenter,
                OverlayPosition::BottomCenter,
                OverlayPosition::LeftCenter,
                OverlayPosition::RightCenter,
                OverlayPosition::TopLeft,
                OverlayPosition::TopRight,
                OverlayPosition::BottomLeft,
                OverlayPosition::BottomRight,
            ] {
                config.position = position;
                sender
                    .update(frame.clone(), config.clone())
                    .expect("update");
                overlay
                    .wait_for_idle(Duration::from_secs(2))
                    .expect("render barrier");
                let diagnostics = overlay.diagnostics();
                assert!(diagnostics.visible);
                assert!(diagnostics.width > 0 && diagnostics.height > 0);
                let [left, top, right, bottom] = diagnostics.monitor_bounds;
                assert!(diagnostics.x >= left && diagnostics.y >= top);
                assert!(
                    i64::from(diagnostics.x) + i64::from(diagnostics.width) <= i64::from(right)
                );
                assert!(
                    i64::from(diagnostics.y) + i64::from(diagnostics.height) <= i64::from(bottom)
                );
                let probe = overlay.verify_no_input().expect("visible HWND probe");
                assert!(
                    probe.layered && probe.topmost && probe.mouse_passthrough && probe.no_activate
                );
                assert_eq!(probe.hittest, HTTRANSPARENT as isize);
                assert_eq!(probe.foreground_unchanged_on_last_show, Some(true));
                assert!(probe.foreground_unchanged);
                assert_eq!(
                    unsafe { GetForegroundWindow() }.0 as isize,
                    foreground_at_start,
                    "no-input test requires that the user not change foreground during the test"
                );
            }
            let monitor = primary_monitor().unwrap();
            let mut small_height = None;
            for (offset, font_size, position) in [
                (31, 10, OverlayPosition::TopCenter),
                (47, 20, OverlayPosition::TopCenter),
                (62, 10, OverlayPosition::BottomRight),
            ] {
                let anchor = Anchor {
                    left: monitor.left + offset,
                    top: monitor.top + offset,
                    right: monitor.left + offset + 240,
                    bottom: monitor.top + offset + 160,
                };
                config.anchor = Some(anchor);
                config.font_size = font_size;
                config.position = position;
                sender.update(frame.clone(), config.clone()).unwrap();
                overlay.wait_for_idle(Duration::from_secs(2)).unwrap();
                let diagnostics = overlay.diagnostics();
                assert!(diagnostics.visible);
                let mut actual = RECT::default();
                unsafe { GetWindowRect(HWND(diagnostics.hwnd as *mut c_void), &mut actual) }.unwrap();
                match position {
                    OverlayPosition::TopCenter => {
                        assert_eq!(actual.top, anchor.top, "OSD top gap");
                        assert!((actual.left + actual.right - anchor.left - anchor.right).abs() <= 1);
                        let actual_height = actual.bottom - actual.top;
                        assert_eq!(actual_height, diagnostics.content_height);
                        if let Some(smaller) = small_height {
                            assert!(smaller < actual_height, "panel follows glyph height, not the maximum setting");
                        } else {
                            small_height = Some(actual_height);
                        }
                    }
                    OverlayPosition::BottomRight => {
                        assert_eq!(actual.bottom, anchor.bottom, "OSD bottom gap");
                        assert_eq!(actual.right, anchor.right, "OSD right gap");
                    }
                    _ => unreachable!(),
                }
            }
            sender
                .update(OsdFrame::default(), config.clone())
                .expect("empty frame");
            overlay
                .wait_for_idle(Duration::from_secs(2))
                .expect("hide barrier");
            let hidden = overlay.diagnostics();
            assert!(!hidden.visible);
            assert_eq!(hidden.allocated_bitmap_bytes, 0);
            assert_eq!((hidden.width, hidden.height), (1, 1));
            config.enabled = false;
            sender
                .update(frame, config.clone())
                .expect("disabled update");
            overlay
                .wait_for_idle(Duration::from_secs(2))
                .expect("disabled barrier");
            assert!(!overlay.diagnostics().visible);
            let started = Instant::now();
            overlay.shutdown().expect("bounded shutdown and join");
            assert!(started.elapsed() < Duration::from_secs(4));
            overlay.shutdown().expect("idempotent shutdown");
            let closed = overlay.diagnostics();
            assert_eq!(closed.hwnd, 0);
            assert!(!closed.worker_running && !closed.visible);
            assert_eq!(closed.allocated_bitmap_bytes, 0);
            assert!(sender.update(OsdFrame::default(), config).is_err());
            eprintln!("OSD no-input styles/hittest/show/hide/join smoke passed; initial report: {initial:?}");
        }
    }
}

#[cfg(not(windows))]
mod unsupported {
    use super::*;
    use std::time::Duration;

    /// 非 Windows 平台没有前台窗口客户区。
    pub fn foreground_window_client_rect() -> Option<Anchor> {
        None
    }

    /// 非 Windows 平台没有可贴住的窗口。
    pub fn window_client_rect(_pid: u32) -> Option<Anchor> {
        None
    }

    
    pub struct NativeOverlay;
    #[derive(Clone)]
    pub struct OverlaySender;
    impl NativeOverlay {
        /// 非 Windows 平台无法创建浮层，直接返回错误。
        pub fn new() -> Result<Self, String> {
            Err("NativeOverlay requires Windows".into())
        }
        /// 非 Windows 平台的占位发送器。
        pub fn sender(&self) -> OverlaySender {
            OverlaySender
        }
        /// 非 Windows 平台返回默认诊断，表示浮层不存在。
        pub fn diagnostics(&self) -> OverlayDiagnostics {
            OverlayDiagnostics::default()
        }
        /// 非 Windows 平台无需清理。
        pub fn shutdown(&mut self) -> Result<(), String> {
            Ok(())
        }
        /// 非 Windows 平台没有工作线程，等待即失败。
        pub fn wait_for_idle(&self, _timeout: Duration) -> Result<(), String> {
            Err("NativeOverlay requires Windows".into())
        }
        /// 非 Windows 平台无法做无输入验收。
        pub fn verify_no_input(&self) -> Result<OverlayVerification, String> {
            Err("NativeOverlay requires Windows".into())
        }
    }
    impl OverlaySender {
        /// 非 Windows 平台拒绝一切更新。
        pub fn update(&self, _frame: OsdFrame, _config: OverlayConfig) -> Result<(), String> {
            Err("NativeOverlay requires Windows".into())
        }
    }
}
#[cfg(not(windows))]
pub use unsupported::{foreground_window_client_rect, window_client_rect, NativeOverlay, OverlaySender};

#[cfg(test)]
mod tests {
    use super::*;

    /// 桌面/软件场景按 16 逻辑像素内缩悬浮；游戏贴靠锚点保持贴齐顶部。
    #[test]
    fn floating_bounds_keep_osd_away_from_window_and_screen_edges() {
        let monitor = MonitorBounds { left: 0, top: 0, right: 1920, bottom: 1080 };
        let desktop = floating_bounds(monitor, 96).unwrap();
        assert_eq!(desktop, MonitorBounds { left: 16, top: 16, right: 1904, bottom: 1064 });
        let placed = place_overlay(desktop, 400, 21, OverlayPosition::TopCenter).unwrap();
        assert_eq!((placed.x, placed.y), (760, 16));

        // 高 DPI 下边距按物理像素等比放大。
        let high_dpi = floating_bounds(monitor, 144).unwrap();
        assert_eq!(high_dpi.top, 24);

        // 普通软件/应用窗口：锚定到窗口客户区后再内缩，不贴窗口顶边。
        let app = Anchor { left: 200, top: 100, right: 1400, bottom: 900 };
        let app_bounds = anchor_bounds(Some(app), monitor);
        let placed = place_overlay(floating_bounds(app_bounds, 96).unwrap(), 400, 21, OverlayPosition::TopCenter).unwrap();
        assert_eq!(placed.y, 116);
        assert!(placed.x >= app_bounds.left + 16);

        // 游戏贴靠不使用内缩，仍紧贴游戏客户区顶部中间。
        let game = Anchor { left: 100, top: 80, right: 1600, bottom: 900 };
        let game_bounds = anchor_bounds(Some(game), monitor);
        let placed = place_overlay(game_bounds, 400, 21, OverlayPosition::TopCenter).unwrap();
        assert_eq!(placed.y, 80);

        // 极小区域放不下双边距时退回原区域，避免负尺寸。
        let tiny = MonitorBounds { left: 0, top: 0, right: 20, bottom: 10 };
        assert_eq!(floating_bounds(tiny, 96).unwrap(), tiny);
    }

    /// 有可见的窗口客户区就贴窗，只有不可见的锚点才回退。
    #[test]
    fn anchor_uses_visible_client_bounds_even_for_small_windows() {
        let monitor = MonitorBounds {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        };
        // 没有游戏：整块屏。
        assert_eq!(anchor_bounds(None, monitor), monitor);
        // 正常窗口：按窗口客户区摆位。
        let game = Anchor {
            left: 100,
            top: 80,
            right: 1600,
            bottom: 900,
        };
        assert_eq!(
            anchor_bounds(Some(game), monitor),
            MonitorBounds {
                left: 100,
                top: 80,
                right: 1600,
                bottom: 900
            }
        );
        // 跨出屏幕的部分被裁掉，不会把面板推到看不见的地方。
        let overflowing = Anchor {
            left: -50,
            top: -20,
            right: 2100,
            bottom: 1200,
        };
        assert_eq!(anchor_bounds(Some(overflowing), monitor), monitor);
        // 被最小化成 0×0：退回整块屏，而不是算出负宽高。
        let minimized = Anchor {
            left: 10,
            top: 10,
            right: 10,
            bottom: 10,
        };
        assert_eq!(anchor_bounds(Some(minimized), monitor), monitor);
        let tiny = Anchor {
            left: 10,
            top: 10,
            right: 300,
            bottom: 200,
        };
        let bounds = anchor_bounds(Some(tiny), monitor);
        assert_eq!(bounds, MonitorBounds { left: 10, top: 10, right: 300, bottom: 200 });
        let placed = place_overlay(bounds, 290, 40, OverlayPosition::TopCenter).unwrap();
        assert_eq!((placed.x, placed.y, placed.width), (10, 10, 290));
    }

    /// 八种位置都基于完整显示器矩形计算，负坐标显示器也要正确。
    #[test]
    fn eight_positions_use_full_monitor_bounds_with_negative_coordinates() {
        let bounds = MonitorBounds {
            left: -1920,
            top: -1080,
            right: 0,
            bottom: 0,
        };
        let cases = [
            (OverlayPosition::TopCenter, (-1060, -1080)),
            (OverlayPosition::BottomCenter, (-1060, -80)),
            (OverlayPosition::LeftCenter, (-1920, -580)),
            (OverlayPosition::RightCenter, (-200, -580)),
            (OverlayPosition::TopLeft, (-1920, -1080)),
            (OverlayPosition::TopRight, (-200, -1080)),
            (OverlayPosition::BottomLeft, (-1920, -80)),
            (OverlayPosition::BottomRight, (-200, -80)),
        ];
        for (position, expected) in cases {
            let placed = place_overlay(bounds, 200, 80, position).unwrap();
            assert_eq!((placed.x, placed.y), expected, "{position:?}");
            assert_eq!((placed.width, placed.height), (200, 80));
            assert!(!placed.clipped);
        }
    }

    /// 顶部居中在 1080p/2K/4K 下都必须真正居中。
    #[test]
    fn top_center_is_centred_on_1080p_2k_and_4k() {
        // 用户要求「适配 1080p / 2K / 4K 屏幕居中」。居中算法本身与分辨率无关，
        // 但必须验证三种典型分辨率（含 4K 的整数倍关系）都不会因为取整而偏 1px。
        // 每条都检查「左右两侧留白相等或相差 1px」——这是像素取整能保证的极限。
        let screens = [
            ("1080p", 0, 0, 1920, 1080),
            ("2K", 0, 0, 2560, 1440),
            ("4K", 0, 0, 3840, 2160),
            // 4K 常见的高 DPI 逻辑分辨率（150% 缩放后），坐标仍是逻辑像素
            ("4K@150%", 0, 0, 2560, 1440),
        ];
        // 用一组真实的 OSD 宽度：19 项芯片全开时的典型宽度
        for width in [400i64, 785, 1200] {
            for (name, left, top, right, bottom) in screens {
                let bounds = MonitorBounds {
                    left,
                    top,
                    right,
                    bottom,
                };
                let placed = place_overlay(bounds, width, 21, OverlayPosition::TopCenter)
                    .unwrap_or_else(|e| panic!("{name} w={width}: {e}"));
                let monitor_width = i64::from(right - left);
                let left_gap = i64::from(placed.x) - i64::from(left);
                let right_gap =
                    monitor_width - left_gap - i64::from(placed.width);
                assert!(
                    (left_gap - right_gap).abs() <= 1,
                    "{name} w={width}: left gap {left_gap} vs right gap {right_gap} must differ by at most 1px"
                );
                // 顶端必须贴齐显示器顶部（TopCenter 语义）
                assert_eq!(placed.y, top, "{name} w={width}: top edge must touch monitor top");
                assert!(!placed.clipped, "{name} w={width}: a 400..1200px bar must fit");
            }
        }
    }

    /// 字号随 DPI 缩放，4K@150% 与 1080p 的视觉比例一致。
    #[test]
    fn font_scaling_tracks_dpi_so_4k_at_150_percent_matches_1080p_proportion() {
        // 4K@150% 与 1080p@100% 的逻辑分辨率相同（2560x1440 vs 1920x1080 不同，
        // 但 4K@200% 才是 1920x1080）。这里验证字号随 DPI 线性放大，
        // 保证同一「逻辑字号」在三种屏幕上占屏比例一致。
        // 12 逻辑像素在 100% / 125% / 150% / 200% 下的物理像素数。
        assert_eq!(scale_logical(12, 96).unwrap(), 12);
        assert_eq!(scale_logical(12, 120).unwrap(), 15);
        assert_eq!(scale_logical(12, 144).unwrap(), 18);
        assert_eq!(scale_logical(12, 192).unwrap(), 24);
        // 4K@200% 的物理字号是 1080p@100% 的两倍，正好抵消分辨率的两倍，
        // 所以两者在各自屏幕上的**视觉大小相同**。这条是「适配三种屏幕」的核心保证。
        let at_1080p = scale_logical(12, 96).unwrap();
        let at_4k_200 = scale_logical(12, 192).unwrap();
        assert_eq!(
            at_4k_200,
            at_1080p * 2,
            "4K@200% must render the same logical size as 1080p@100%"
        );
    }

    /// 内容超出屏幕时被夹紧；非法边界必须报错而不是画出界。
    #[test]
    fn oversized_content_clamps_to_monitor_and_invalid_bounds_are_errors() {
        let bounds = MonitorBounds {
            left: -200,
            top: 40,
            right: 800,
            bottom: 740,
        };
        let placed = place_overlay(bounds, 5000, 900, OverlayPosition::BottomRight).unwrap();
        assert_eq!(
            (placed.x, placed.y, placed.width, placed.height),
            (-200, 40, 1000, 700)
        );
        assert!(placed.clipped);
        assert!(place_overlay(bounds, 0, 10, OverlayPosition::TopLeft).is_err());
        assert!(place_overlay(
            MonitorBounds {
                right: -201,
                ..bounds
            },
            1,
            1,
            OverlayPosition::TopLeft,
        )
        .is_err());
        assert!(surface_pixels(0, 1).is_err());
        assert!(surface_pixels(i32::MAX, i32::MAX).is_err());
        assert_eq!(surface_pixels(200, 40).unwrap(), 8000);
    }

    /// 字号与间距按逻辑像素缩放，不能按磅值换算。
    #[test]
    fn dpi_font_and_gap_scaling_uses_logical_pixels_not_points() {
        assert_eq!(scale_logical(14, 96).unwrap(), 14);
        assert_eq!(scale_logical(14, 144).unwrap(), 21);
        assert_eq!(scale_logical(14, 192).unwrap(), 28);
        assert_eq!(scale_logical(10, 120).unwrap(), 13);
        assert_eq!(scale_logical(0, 144).unwrap(), 0);
        assert!(scale_logical(14, 0).is_err());
        assert!(scale_logical(u32::MAX, u32::MAX).is_err());
        // The portable OSD sizes text in CSS px and the browser maps them to device
        // px through the system factor; the native OSD must land on the same device
        // pixel for the two to look alike at every reachable font size (settings
        // clamps 10..=20). CSS px * dpi / 96 rounded once equals this helper.
        for font_size in 10..=20u32 {
            for dpi in [96u32, 120, 144, 168, 192] {
                let expected = ((f64::from(font_size) * f64::from(dpi) / 96.0).round()) as i32;
                assert_eq!(
                    scale_logical(font_size, dpi).unwrap(),
                    expected,
                    "font {font_size} at {dpi} DPI must match the browser's CSS px mapping"
                );
            }
        }
    }

    /// 段间距只能来自块边界与内边距，不得额外引入空隙。
    #[test]
    fn received_boundaries_and_padding_are_the_only_gap_sources() {
        assert_eq!(measured_row_width(&[20, 30, 40], 10).unwrap(), 110);
        assert_eq!(measured_row_width(&[20, 30, 40], 0).unwrap(), 90);
        assert_eq!(
            measured_block_size(&[110, 40], &[20, 24], 10, 0).unwrap(),
            Some((130, 54))
        );
        assert_eq!(
            measured_block_size(&[90], &[20], 0, 0).unwrap(),
            Some((90, 20))
        );
        assert_eq!(measured_block_size(&[], &[], 10, 0).unwrap(), None);
        assert!(measured_row_width(&[-1], 10).is_err());
        assert!(measured_block_size(&[10], &[], 10, 0).is_err());
    }

    #[test]
    fn panel_uses_ink_height_and_only_inter_row_gap() {
        for gap in [0, 1, 10, 255] {
            assert_eq!(
                measured_block_size(&[90], &[13], gap, 0).unwrap(),
                Some((90 + 2 * i64::from(gap), 13)),
                "odd ink height must not gain even a pixel of padding"
            );
            assert_eq!(
                measured_block_size(&[90, 40], &[13, 12], gap, 0).unwrap(),
                Some((90 + 2 * i64::from(gap), 25 + i64::from(gap))),
                "gap separates rows, not the outer vertical edges"
            );
        }
    }

    #[test]
    fn each_field_uses_its_own_ink_box_and_half_pixel_when_needed() {
        let mut mask = vec![0; 4 * 10];
        mask[3 * 4] = 0x00ff_ffff;
        mask[5 * 4] = 0x007f_7f7f;
        mask[6 * 4 + 3] = 0x007f_7f7f; // Outside this field's width.
        assert_eq!(glyph_ink_rows(&mask, 4, 3), Some((3, 6)));
        assert_eq!(glyph_ink_rows(&mask, 4, 4), Some((3, 7)));
        for (source_y, top, height, half_pixel, line_height, ink_top, ink_bottom) in [
            (3, 8, 3, true, 20, 3, 6),
            (3, 8, 4, false, 20, 3, 7),
            (3, 7, 4, true, 19, 3, 7),
            (4, 0, 20, false, 20, 2, 26),
        ] {
            let ink = centered_ink_rows(line_height, ink_top, ink_bottom).unwrap();
            assert_eq!(ink, CenteredInk { source_y, line_y: top, height, half_pixel });
            assert_eq!(2 * ink.line_y + ink.height + usize::from(ink.half_pixel), line_height as usize);
        }
        assert_eq!(glyph_ink_rows(&[0xff00_0000; 4], 2, 2), None);
        assert_eq!(glyph_ink_rows(&[], 0, 0), None);
        assert!(centered_ink_rows(0, 3, 7).is_err());
        assert!(centered_ink_rows(20, 7, 7).is_err());
        assert!(centered_ink_rows(20, 7, 3).is_err());
    }

    #[test]
    fn panel_stays_flush_when_ink_height_changes() {
        let bounds = MonitorBounds { left: -180, top: 34, right: 1740, bottom: 1114 };
        for height in [9, 14, 19, 32] {
            for (position, top_edge) in [
                (OverlayPosition::TopLeft, true),
                (OverlayPosition::TopCenter, true),
                (OverlayPosition::TopRight, true),
                (OverlayPosition::BottomLeft, false),
                (OverlayPosition::BottomCenter, false),
                (OverlayPosition::BottomRight, false),
            ] {
                let panel = place_overlay(bounds, 400, i64::from(height), position).unwrap();
                assert_eq!(panel.height, height);
                if top_edge {
                    assert_eq!(panel.y, bounds.top);
                } else {
                    assert_eq!(panel.y + panel.height, bounds.bottom);
                }
            }
        }
        assert_eq!(first_row_y(150, 100, OverlayPosition::BottomCenter), -50);
        assert_eq!(first_row_y(150, 100, OverlayPosition::TopCenter), 0);
        assert_eq!(first_row_y(150, 100, OverlayPosition::LeftCenter), -25);
    }

    /// 放得下就整块保留，换行时不能把标签与数值拆到两行。
    #[test]
    fn fitting_family_wraps_as_a_whole_instead_of_orphaning_its_label() {
        // CPU(label + 2 values) is 62px; GPU(label + value) is 54px.
        // A segment-only wrap would leave the GPU label at the end of row one.
        let widths = [16, 18, 20, 24, 26];
        assert_eq!(
            wrapped_segment_ranges(&widths, &[0, 3], 100, 4).unwrap(),
            vec![0..3, 3..5]
        );
        assert_eq!(
            wrapped_segment_ranges(&widths, &[], 100, 4).unwrap(),
            vec![0..4, 4..5],
            "old frames without block metadata retain segment-level wrapping"
        );
        assert_eq!(
            wrapped_segment_ranges(&[20, 30], &[0, 1], 60, 10).unwrap(),
            vec![0..2],
            "an exact fit uses one boundary gap, not an extra block gap"
        );
        assert_eq!(available_row_width(130, 10).unwrap(), 110);
        assert_eq!(available_row_width(130, 0).unwrap(), 130);
        assert_eq!(available_row_width(5, 10).unwrap(), 0);
        assert!(available_row_width(0, 10).is_err());
        assert!(available_row_width(130, -1).is_err());
        assert_eq!(
            wrapped_segment_ranges(
                &[20, 30, 40],
                &[0],
                available_row_width(130, 10).unwrap(),
                10
            )
            .unwrap(),
            vec![0..3]
        );
    }

    /// 超宽块退化为逐段摆放，且必须保证每次都有进展（不死循环）。
    #[test]
    fn oversized_blocks_fall_back_to_segments_and_always_advance() {
        assert_eq!(
            wrapped_segment_ranges(&[8, 10, 10, 80, 0, 10, 6, 6], &[0, 1, 6], 25, 2).unwrap(),
            vec![0..1, 1..3, 3..4, 4..6, 6..8]
        );
        assert_eq!(
            wrapped_segment_ranges(&[0, 0, 50], &[0], 0, 2).unwrap(),
            vec![0..1, 1..2, 2..3]
        );
        assert_eq!(
            wrapped_segment_ranges(&[i32::MAX, i32::MAX], &[0], 1, 0).unwrap(),
            vec![0..1, 1..2]
        );
        assert!(wrapped_segment_ranges(&[], &[], 0, 0).unwrap().is_empty());
    }

    /// 任意小规模切分下，每个分段都只出现一次、不丢不重。
    #[test]
    fn wrap_boundaries_preserve_every_segment_exactly_once_for_all_small_partitions() {
        let source_widths = [0, 3, 0, 27, i32::MAX, 2];
        for count in 1..=source_widths.len() {
            let widths = &source_widths[..count];
            let mut partitions = vec![Vec::new()]; // Legacy boundaries too.
            for cuts in 0..(1usize << (count - 1)) {
                let mut starts = vec![0];
                for index in 1..count {
                    if cuts & (1usize << (index - 1)) != 0 {
                        starts.push(index);
                    }
                }
                partitions.push(starts);
            }
            for starts in partitions {
                for available in [0, 1, 3, 27, 30, i64::from(i32::MAX)] {
                    for gap in [0, 1, 10, 255] {
                        let rows = wrapped_segment_ranges(widths, &starts, available, gap).unwrap();
                        let received: Vec<usize> =
                            rows.iter().flat_map(|row| row.clone()).collect();
                        assert_eq!(received, (0..count).collect::<Vec<_>>());
                        assert!(rows.len() <= count && rows.iter().all(|row| !row.is_empty()));
                        for row in &rows {
                            assert!(
                                row.len() == 1
                                    || measured_row_width(&widths[row.clone()], gap).unwrap()
                                        <= available
                            );
                        }
                        for (index, &start) in starts.iter().enumerate() {
                            let end = starts.get(index + 1).copied().unwrap_or(count);
                            if measured_row_width(&widths[start..end], gap).unwrap() <= available {
                                assert!(rows
                                    .iter()
                                    .any(|row| row.start <= start && row.end >= end));
                            }
                        }
                    }
                }
            }
        }
    }

    /// 块元数据非法时必须报错，不能悄悄丢分段。
    #[test]
    fn malformed_block_metadata_is_rejected_instead_of_losing_segments() {
        for starts in [
            vec![1],
            vec![0, 0],
            vec![0, 3],
            vec![0, 2, 1],
            vec![0, 1, 2, 3],
        ] {
            assert!(wrapped_segment_ranges(&[1, 1, 1], &starts, 10, 1).is_err());
        }
        assert!(wrapped_segment_ranges(&[], &[0], 10, 1).is_err());
        assert!(wrapped_segment_ranges(&[1], &[], -1, 1).is_err());
        assert!(wrapped_segment_ranges(&[-1], &[], 10, 1).is_err());
        assert!(wrapped_segment_ranges(&[1], &[], 10, -1).is_err());
        assert!(wrapped_segment_ranges(&[0; MAX_SEGMENTS + 1], &[], 10, 0).is_err());
        assert!(validate_block_starts(1, &vec![0; MAX_SEGMENTS + 1]).is_err());
        let wrong_rows = OsdFrame {
            rows: vec![vec![]],
            block_starts: vec![vec![], vec![]],
        };
        assert!(validate_update(&wrong_rows, &OverlayConfig::default()).is_err());
    }

    /// 背景不透明度只影响背景，不淡化文字也不改调色板。
    #[test]
    fn background_alpha_never_fades_solid_text_or_changes_rgb_palette() {
        let green = [0x38, 0xff, 0x98]; // Presentation layer's original OSD_GREEN.
        assert_eq!(background_alpha(0), 0);
        assert_eq!(background_alpha(30), 77);
        assert_eq!(background_alpha(100), 255);
        for opacity in [0, 20, 30, 50, 100] {
            let background = u32::from(background_alpha(opacity)) << 24;
            assert_eq!(composite_glyph(background, green, 0), background);
            assert_eq!(
                composite_glyph(background, green, 255).to_le_bytes(),
                [0x98, 0xff, 0x38, 0xff]
            );
        }
        assert_eq!(
            composite_glyph(0, [255, 255, 255], 128).to_le_bytes(),
            [128, 128, 128, 128]
        );
        assert_eq!(
            composite_glyph(77 << 24, [255, 255, 255], 128).to_le_bytes(),
            [128, 128, 128, 166]
        );
    }

    /// 圆角只裁四个角带，中间区域像素必须保持不变。
    #[test]
    fn rounded_corners_clip_only_the_four_corner_bands() {
        // The outside corner pixel of a 3px radius is fully clipped, the pixel
        // just inside it is antialiased, and interior pixels never change.
        assert_eq!(rounded_corner_coverage(0, 0, 60, 24, 3), 0);
        let edge = rounded_corner_coverage(1, 0, 60, 24, 3);
        assert!(
            edge > 0 && edge < 255,
            "corner edge must be antialiased: {edge}"
        );
        assert_eq!(rounded_corner_coverage(3, 3, 60, 24, 3), 255);
        assert_eq!(rounded_corner_coverage(30, 12, 60, 24, 3), 255);
        assert_eq!(rounded_corner_coverage(59, 23, 60, 24, 3), 0);
        assert_eq!(rounded_corner_coverage(30, 0, 60, 24, 3), 255); // top edge, not a corner
        assert_eq!(rounded_corner_coverage(0, 12, 60, 24, 3), 255); // left edge, not a corner
                                                                    // A radius larger than half the surface degenerates to a rounded cap,
                                                                    // never an out-of-range index or a fully transparent box.
        let capped = rounded_corner_coverage(0, 0, 4, 4, 99);
        assert!(capped < 255, "oversized radius must still round: {capped}");
        assert_eq!(rounded_corner_coverage(2, 2, 4, 4, 99), 255);
        assert_eq!(rounded_corner_coverage(0, 0, 60, 24, 0), 255);
        assert_eq!(rounded_corner_coverage(0, 0, 0, 0, 3), 255);
    }

    /// 圆角裁剪要保持预乘 alpha 不变量，非角带像素不被改写。
    #[test]
    fn rounded_corner_clipping_keeps_premultiplied_alpha_and_untouched_pixels() {
        let (width, height) = (8i32, 6i32);
        let opaque = [0x98u8, 0xff, 0x38, 0xff]; // premultiplied BGRA of solid green
        let mut pixels = vec![u32::from_le_bytes(opaque); (width * height) as usize];
        apply_rounded_corners(&mut pixels, width, height, 3);
        let at = |x: usize, y: usize| pixels[y * width as usize + x].to_le_bytes();
        assert_eq!(at(0, 0)[3], 0, "outer corner must be clipped away");
        assert_eq!(at(3, 3), opaque, "interior must be untouched");
        assert_eq!(
            at(4, 0),
            opaque,
            "top edge outside the corner band is opaque"
        );
        // Every surviving pixel stays premultiplied: no channel exceeds alpha.
        for pixel in &pixels {
            let [blue, green, red, alpha] = pixel.to_le_bytes();
            assert!(blue <= alpha && green <= alpha && red <= alpha);
        }
        // A zero radius or an undersized buffer must be a no-op, not a panic.
        let mut untouched = vec![u32::from_le_bytes(opaque); 4];
        apply_rounded_corners(&mut untouched, width, height, 0);
        assert_eq!(untouched, vec![u32::from_le_bytes(opaque); 4]);
        apply_rounded_corners(&mut untouched, width, height, 3);
        assert_eq!(untouched, vec![u32::from_le_bytes(opaque); 4]);
    }

    /// 抗锯齿合成结果必须始终是预乘 BGRA。
    #[test]
    fn antialias_composition_always_produces_premultiplied_bgra() {
        for opacity in [0, 20, 30, 100] {
            for coverage in 0..=255u8 {
                let bg = u32::from(background_alpha(opacity)) << 24;
                let pixel = composite_glyph(bg, [0xda, 0x4e, 0x4e], coverage).to_le_bytes();
                assert!(pixel[0] <= pixel[3] && pixel[1] <= pixel[3] && pixel[2] <= pixel[3]);
                if coverage == 0 && opacity == 0 {
                    assert_eq!(pixel, [0; 4]);
                }
            }
        }
        assert_eq!(mask_coverage(0), 0);
        assert_eq!(mask_coverage(0x00ff_ffff), 255);
        assert_eq!(mask_coverage(0x007f_7f7f), 127);
    }

    /// 空行不显示；中文 RGB 文本原样接受，不做改写。
    #[test]
    fn empty_rows_are_hidden_and_chinese_rgb_text_is_accepted_without_rewriting() {
        let empty = OsdFrame {
            rows: vec![
                vec![],
                vec![OsdSegment {
                    text: "  ".into(),
                    color: [255; 3],
                }],
            ],
            ..Default::default()
        };
        assert!(frame_is_empty(&OsdFrame::default()));
        assert!(frame_is_empty(&empty));
        assert!(row_is_empty(&empty.rows[1]));
        let chinese = OsdFrame {
            rows: vec![vec![OsdSegment {
                text: "显卡温度".into(),
                color: [0x44, 0xa5, 0xfc],
            }]],
            ..Default::default()
        };
        assert!(!frame_is_empty(&chinese));
        validate_update(&chinese, &OverlayConfig::default()).unwrap();
        assert_eq!(chinese.rows[0][0].text, "显卡温度");
        assert_eq!(chinese.rows[0][0].color, [0x44, 0xa5, 0xfc]);
    }

    /// 非法配置项与超限帧必须被拒绝。
    #[test]
    fn invalid_configuration_controls_and_oversized_frames_are_rejected() {
        let mut config = OverlayConfig::default();
        config.font_size = 0;
        assert!(validate_update(&OsdFrame::default(), &config).is_err());
        config.font_size = 14;
        config.opacity = 101;
        assert!(validate_update(&OsdFrame::default(), &config).is_err());
        config.opacity = 30;
        for text in ["CPU\nGPU", "CPU\0GPU", "CPU\tGPU"] {
            let frame = OsdFrame {
                rows: vec![vec![OsdSegment {
                    text: text.into(),
                    color: [255; 3],
                }]],
                ..Default::default()
            };
            assert!(validate_update(&frame, &config).is_err());
        }
        let too_long = OsdFrame {
            rows: vec![vec![OsdSegment {
                text: "文".repeat(MAX_SEGMENT_UTF16 + 1),
                color: [255; 3],
            }]],
            ..Default::default()
        };
        assert!(validate_update(&too_long, &config).is_err());
        assert!(validate_update(
            &OsdFrame {
                rows: vec![vec![]; MAX_ROWS + 1],
                ..Default::default()
            },
            &config
        )
        .is_err());
    }
}
