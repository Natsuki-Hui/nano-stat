//! 渲染无关的 OSD 数据契约：位置、锚点、配置、帧与字号上限。
//!
//! 该模块属于最内层模型层，不依赖 Win32、Slint、采集或设置存储。
//! OSD 渲染后端、展示格式化和应用策略都只依赖这里的纯数据类型，
//! 避免业务代码为了几个结构体反向依赖整个 Win32 浮层实现。

/// 悬浮面板的停靠方位。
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
    /// 要贴住的目标矩形：游戏窗口客户区；`None` 表示使用整块显示器定位。
    pub anchor: Option<Anchor>,
    /// `true`：贴齐目标顶部（游戏贴游戏窗口、非游戏贴屏幕顶部）；`false`：内缩留白。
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
            docked: true,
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

/// 设置界面允许的最大字号。
pub(crate) const MAX_FONT_SIZE: u8 = 20;