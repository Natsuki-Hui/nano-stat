//! 硬件信息数据类型定义
//!
//! 定义所有硬件信息相关的数据结构，用于前后端通信

use serde::{Deserialize, Serialize};

/// 完整的硬件概览信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardwareOverview {
    /// CPU 信息
    pub cpu: CpuInfo,
    /// GPU 信息
    pub gpu: Option<GpuInfo>,
    /// 内存信息
    pub memory: MemoryInfo,
    /// 磁盘列表
    pub disks: Vec<DiskInfo>,
    /// 网络信息
    pub network: NetworkInfo,
    /// 显示器信息（当前分辨率与刷新率）
    pub display: DisplayInfo,
}

/// 显示器信息
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct DisplayInfo {
    /// 当前分辨率宽度 (物理像素)
    pub width: u32,
    /// 当前分辨率高度 (物理像素)
    pub height: u32,
    /// 当前刷新率 (Hz)
    pub refresh_rate: u32,
}

/// CPU 详细信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CpuInfo {
    /// CPU 名称（如 "Intel Core i5-10600KF"）
    pub name: String,
    /// 核心数
    pub cores: u32,
    /// 线程数
    pub threads: u32,
    /// 当前频率 (MHz)
    pub frequency: u64,
    /// CPU 使用率 (0-100)
    pub usage: f32,
    /// CPU 温度 (摄氏度，可能不可用)
    pub temperature: Option<f32>,
    /// 每核心使用率
    pub per_core_usage: Vec<f32>,
}

/// GPU 详细信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GpuInfo {
    /// GPU 名称（如 "NVIDIA GeForce RTX 3070"）
    pub name: String,
    /// 品牌
    pub brand: String,
    /// 显存大小 (MB)
    pub vram_total: u64,
    /// 已用显存 (MB)
    pub vram_used: u64,
    /// GPU 使用率 (0-100)
    pub usage: f32,
    /// GPU 温度 (摄氏度)
    pub temperature: Option<f32>,
    /// 功耗 (W)
    pub power_usage: Option<f32>,
    /// 核心频率 (MHz)
    pub core_clock: Option<u32>,
    /// 显存频率 (MHz)
    pub memory_clock: Option<u32>,
    /// PCIe 信息
    pub pcie_info: Option<String>,
    /// 驱动版本
    pub driver_version: Option<String>,
}

/// 内存信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryInfo {
    /// 总内存 (MB)
    pub total: u64,
    /// 已用内存 (MB)
    pub used: u64,
    /// 可用内存 (MB)
    pub available: u64,
    /// 使用率 (0-100)
    pub usage: f32,
    /// 内存类型（如 "DDR4"）
    pub memory_type: Option<String>,
    /// 内存频率 (MHz)
    pub frequency: Option<u32>,
}

/// 磁盘信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskInfo {
    /// 磁盘名称
    pub name: String,
    /// 挂载点
    pub mount_point: String,
    /// 磁盘类型（SSD/HDD）
    pub disk_type: String,
    /// 总容量 (GB)
    pub total: f64,
    /// 已用空间 (GB)
    pub used: f64,
    /// 可用空间 (GB)
    pub available: f64,
    /// 使用率 (0-100)
    pub usage: f32,
}

/// 网络信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkInfo {
    /// 网络接口列表
    pub interfaces: Vec<NetworkInterface>,
}

/// 网络接口信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkInterface {
    /// 接口名称
    pub name: String,
    /// 接收字节数
    pub rx_bytes: u64,
    /// 发送字节数
    pub tx_bytes: u64,
    /// 接收速率 (bytes/s)
    pub rx_rate: f64,
    /// 发送速率 (bytes/s)
    pub tx_rate: f64,
}

/// 实时监控数据（用于游戏内监控）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RealtimeStats {
    /// CPU 使用率 (0-100)
    pub cpu_usage: f32,
    /// CPU 温度
    pub cpu_temp: Option<f32>,
    /// CPU 当前频率 (MHz)
    pub cpu_frequency: Option<u64>,
    /// CPU 封装功耗 (W)
    pub cpu_power: Option<f32>,
    /// GPU 使用率 (0-100)
    pub gpu_usage: f32,
    /// GPU 温度
    pub gpu_temp: Option<f32>,
    /// GPU 核心频率 (MHz)
    pub gpu_clock: Option<u32>,
    /// GPU 功耗 (W)
    pub gpu_power: Option<f32>,
    /// 显存已用 (MB)
    pub vram_used: Option<u64>,
    /// 显存总量 (MB)
    pub vram_total: Option<u64>,
    /// 内存使用率 (0-100)
    pub memory_usage: f32,
    /// 内存已用 (MB)
    pub memory_used: u64,
    /// 内存总量 (MB)
    pub memory_total: u64,
    /// 网络统计
    pub network_stats: NetworkStats,
    /// 磁盘读速率 (MB/s)
    pub disk_read_rate: Option<f64>,
    /// 磁盘写速率 (MB/s)
    pub disk_write_rate: Option<f64>,
    /// 前台是否检测到游戏（全屏窗口）
    pub is_game_active: bool,
    /// 常规 FPS：优先使用实际显示帧率，缺测时回退到目标进程的 Present 速率。
    pub fps: Option<f64>,
    /// 目标游戏自身 Present 速率；不能无条件等同于所有 FG 管线的生成前帧率
    pub fps_raw: Option<f64>,
    /// 原始通道证据：pid-present 不是 FG 前引擎标记，FG 开启时前端不能冒充原始帧
    pub raw_frame_source: Option<String>,
    /// Present 通道 1% Low（p99 帧间隔倒数，至少 100 个有效间隔）
    pub fps_1pct: Option<f64>,
    /// Present 通道 0.1% Low（p99.9 帧间隔倒数，至少 1000 个有效间隔）
    pub fps_01pct: Option<f64>,
    /// Present 通道平均帧间隔 (ms)，不保证所有 FG 实现中均为生成前渲染耗时
    pub frame_time: Option<f64>,
    /// 已关联目标游戏的生成后帧率；没有可靠上屏归因时为 None
    pub fps_display: Option<f64>,
    /// 生成后通道 1% Low；缺测不使用原始通道数值代替
    pub fps_display_1pct: Option<f64>,
    /// 生成后通道 0.1% Low
    pub fps_display_01pct: Option<f64>,
    /// 生成后通道平均帧间隔 (ms)
    pub frame_time_display: Option<f64>,
    /// 显示采集来源：交换链/显示面降级须区分，未验证时为 None
    pub display_source: Option<String>,
    /// 外部采集器状态；丢失、查询失败与竞争不冒充健康数据
    pub display_status: String,
    /// 脱敏的采集错误摘要
    pub display_error: Option<String>,
    /// 当前前台游戏 PID，非游戏时为 None
    pub game_pid: Option<u32>,
    /// 从明确配置读取的 FG 开关；None 表示未知，不等于关闭或生效
    pub fg_enabled: Option<bool>,
    /// 本次应用启动后经过的秒数（单调时钟）
    pub run_time_seconds: u64,
    /// CPU Graphics/iGPU 传感器功耗 (W)，不以独显功耗冒充
    pub igpu_power: Option<f32>,
    /// 图形接口（DX9/DX11/DX12/Vulkan/OpenGL；仅游戏前台且检测成功时非 None）
    pub graphics_api: Option<String>,
    /// PresentMon 逐帧标记或明确开启的模组配置给出的帧生成类型；无可靠证据时为 None。
    pub fg_type: Option<String>,
    /// 时间戳
    pub timestamp: i64,
}

/// 网络统计数据
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkStats {
    /// 下载速率 (KB/s)
    pub download_rate: f64,
    /// 上传速率 (KB/s)
    pub upload_rate: f64,
    /// 延迟 (ms)
    pub latency: Option<f64>,
}

/// 监控设置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitorSettings {
    /// 是否启用游戏内监控
    pub enabled: bool,
    /// 监控面板位置
    pub position: MonitorPosition,
    /// 显示项目
    pub display_items: DisplayItems,
    /// 刷新间隔 (ms)
    pub refresh_interval: u32,
    /// 面板背景不透明度 (0-100)，对应纯黑底的 alpha；默认 30 与游戏加加官方一致
    pub opacity: u8,
    /// 面板文字大小 (px, 10-20)
    pub font_size: u8,
    /// 字段间距 (px, 0-20)：标签与数值、指标与指标、行与行共用同一基准
    #[serde(default = "default_item_gap")]
    pub item_gap: u8,
    /// 显示项目顺序（自定义排序；为空表示使用默认顺序）
    #[serde(default)]
    pub item_order: Vec<String>,
    /// 显示项所在行（1–5，未配置的项位于第 1 行）
    #[serde(default)]
    pub item_rows: std::collections::BTreeMap<String, u8>,
    /// 视觉规格版本；缺失（旧配置）表示需要按游戏加加默认样式迁移一次
    #[serde(default)]
    pub style_version: u32,
}

/// 当前视觉规格版本：纯黑 30% 背景、14px 常规字重、默认 CPU/GPU 排序。
pub const STYLE_VERSION: u32 = 4;

impl MonitorSettings {
    /// 老配置只有一次机会对齐官方默认样式；之后用户手改的值必须原地保留。
    pub fn migrate_style(&mut self) -> bool {
        if self.style_version >= STYLE_VERSION {
            return false;
        }
        self.opacity = 30;
        self.font_size = 14;
        self.item_gap = 10;
        // 默认顺序即“温度 → 频率 → 占用 → 功耗”，清空自定义顺序才回到它。
        self.item_order.clear();
        self.style_version = STYLE_VERSION;
        true
    }
}

/// 监控面板位置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MonitorPosition {
    /// 顶部中间
    TopCenter,
    /// 底部中间
    BottomCenter,
    /// 左侧中间
    LeftCenter,
    /// 右侧中间
    RightCenter,
    /// 左上角
    TopLeft,
    /// 右上角
    TopRight,
    /// 左下角
    BottomLeft,
    /// 右下角
    BottomRight,
}

impl Default for MonitorPosition {
    fn default() -> Self {
        MonitorPosition::TopCenter
    }
}

/// 显示项目配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DisplayItems {
    /// 显示 CPU 使用率
    pub cpu: bool,
    /// 显示 CPU 温度
    pub cpu_temp: bool,
    /// 显示 CPU 功耗
    #[serde(default = "default_true")]
    pub cpu_power: bool,
    /// 显示 GPU 使用率
    pub gpu: bool,
    /// 显示 GPU 温度
    pub gpu_temp: bool,
    /// 显示内存占用百分比
    pub memory: bool,
    /// 显示内存具体占用（已用/总量）
    #[serde(default = "default_true")]
    pub memory_cap: bool,
    /// 显示网络速率
    pub network: bool,
    /// 显示帧率
    pub fps: bool,
    /// 显示 1% Low FPS（帧时间 99 百分位换算）
    #[serde(default)]
    pub fps_1pct: bool,
    /// 显示 Present 通道实际 0.1% Low
    #[serde(default)]
    pub fps_01pct: bool,
    /// 显示集显功耗，必须来自独立的 Graphics/iGPU 传感器
    #[serde(default)]
    pub igpu_power: bool,
    /// 显示当前本地时间（仅游戏界面）
    #[serde(default)]
    pub current_time: bool,
    /// 显示本次监控运行时长（仅游戏界面）
    #[serde(default)]
    pub run_time: bool,
    /// 显示原始帧率（帧生成前游戏自身渲染速率）
    #[serde(default = "default_true")]
    pub fps_raw: bool,
    /// 显示图形接口（DX9/DX11/DX12/Vulkan/OpenGL；字段名与前端 ItemKey 'api' 对应）
    #[serde(default = "default_true")]
    pub api: bool,
    /// 显示帧生成类型（DLSS FG / FSR FG / XeSS FG）
    #[serde(default = "default_true")]
    pub fg_type: bool,
    /// 显示显存占用百分比
    #[serde(default)]
    pub vram: bool,
    /// 显示显存具体占用（已用/总量）
    #[serde(default = "default_true")]
    pub vram_cap: bool,
    /// 显示磁盘读写速率
    #[serde(default)]
    pub disk: bool,
    /// 显示 CPU 频率
    #[serde(default)]
    pub cpu_freq: bool,
    /// 显示 GPU 频率
    #[serde(default)]
    pub gpu_freq: bool,
    /// 显示 GPU 功耗
    #[serde(default)]
    pub gpu_power: bool,
}

/// serde 默认值辅助：新增的 CPU 功耗项对旧配置默认开启
fn default_true() -> bool {
    true
}

/// serde 默认值辅助：字段间距缺省 10px（与游戏加加默认布局一致）
fn default_item_gap() -> u8 {
    10
}

impl Default for DisplayItems {
    fn default() -> Self {
        DisplayItems {
            cpu: true,
            cpu_temp: false,
            cpu_power: true,
            gpu: true,
            gpu_temp: true,
            memory: true,
            memory_cap: true,
            network: true,
            fps: false,
            // 游戏加加核心指标默认开启（频率/功耗默认关，避免悬浮窗过长）
            fps_1pct: true,
            fps_01pct: false,
            igpu_power: false,
            current_time: false,
            run_time: false,
            fps_raw: true,
            api: true,
            fg_type: true,
            vram: true,
            vram_cap: true,
            disk: true,
            cpu_freq: false,
            gpu_freq: false,
            gpu_power: false,
        }
    }
}

impl Default for MonitorSettings {
    fn default() -> Self {
        MonitorSettings {
            enabled: false,
            position: MonitorPosition::default(),
            display_items: DisplayItems::default(),
            refresh_interval: 1000,
            opacity: 30,
            font_size: 14,
            item_gap: 10,
            item_order: Vec::new(),
            item_rows: std::collections::BTreeMap::new(),
            style_version: STYLE_VERSION,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 旧配置（无 style_version）对齐官方默认样式一次；已迁移的配置不能再覆盖用户手改值。
    #[test]
    fn style_migration_runs_once_and_keeps_user_edits() {
        let legacy = r#"{
            "enabled":true,"position":"TopCenter","refresh_interval":1000,
            "opacity":60,"font_size":20,"item_order":["fps","cpu_temp"],
            "display_items":{"cpu":true,"cpu_temp":true,"cpu_power":true,"gpu":true,
                "gpu_temp":true,"memory":false,"memory_cap":true,"network":false,
                "fps":true,"fps_1pct":false,"fps_01pct":false,
                "fps_raw":true,"api":true,"fg_type":false,
                "vram":false,"vram_cap":true,"disk":false,"cpu_freq":true,
                "gpu_freq":true,"gpu_power":true}
        }"#;
        let mut old: MonitorSettings = serde_json::from_str(legacy).unwrap();
        assert!(old.migrate_style());
        assert_eq!((old.opacity, old.font_size), (30, 14));
        assert!(old.item_order.is_empty());
        assert_eq!(old.style_version, STYLE_VERSION);

        // 迁移后用户在设置页改回 80/16 并重排：下次加载不得再被覆盖。
        old.opacity = 80;
        old.font_size = 16;
        old.item_order = vec!["fps".into()];
        let saved = serde_json::to_string(&old).unwrap();
        let reloaded: MonitorSettings = serde_json::from_str(&saved).unwrap();
        assert!(!reloaded.clone().migrate_style());
        assert_eq!((reloaded.opacity, reloaded.font_size), (80, 16));
        assert_eq!(reloaded.item_order, ["fps"]);
    }

    /// 老版本配置必须保留已有显示选择，新指标有独立默认值。
    #[test]
    fn old_settings_keep_choices_and_default_new_items() {
        let text = r#"{
            "enabled":true,"position":"TopRight","refresh_interval":500,
            "opacity":60,"font_size":16,"item_order":["gpu_temp","fps"],
            "display_items":{"cpu":true,"cpu_temp":false,"gpu":true,"gpu_temp":true,
                "memory":true,"network":true,"fps":true,"fps_raw":false,"fg_type":false}
        }"#;
        let settings: MonitorSettings = serde_json::from_str(text).unwrap();
        assert!(settings.display_items.fps);
        assert!(!settings.display_items.fps_raw);
        assert!(!settings.display_items.fps_01pct);
        assert!(!settings.display_items.current_time);
        assert!(settings.item_rows.is_empty());
        assert_eq!(settings.opacity, 60);
        assert_eq!(settings.item_order, ["gpu_temp", "fps"]);
        let round_trip = serde_json::to_value(settings).unwrap();
        assert!(round_trip["display_items"].get("fg_frames").is_none());
    }

    /// 新版本行设置往返序列化不丢失，默认指标全部有布尔开关。
    #[test]
    fn row_settings_round_trip() {
        let mut settings = MonitorSettings::default();
        settings.item_rows.insert("cpu_temp".into(), 2);
        settings.display_items.fps_01pct = true;
        let value = serde_json::to_value(&settings).unwrap();
        let restored: MonitorSettings = serde_json::from_value(value).unwrap();
        assert_eq!(restored.item_rows.get("cpu_temp"), Some(&2));
        assert!(restored.display_items.fps_01pct);
    }
}
