//! Native presentation mirrors overlayItems.ts and monitorColors.ts, not a new FPS model.
use crate::hardware::types::{MonitorPosition, MonitorSettings, RealtimeStats};
use crate::osd_model::{OsdFrame, OsdSegment, OverlayConfig, OverlayPosition};
use chrono::{Local, TimeZone};
use std::collections::BTreeMap;

pub const GREEN: [u8; 3] = [0x38, 0xff, 0x98];
pub const RED: [u8; 3] = [0xda, 0x4e, 0x4e];
pub const YELLOW: [u8; 3] = [0xff, 0xd9, 0x00];
pub const BLUE: [u8; 3] = [0x44, 0xa5, 0xfc];
pub const WHITE: [u8; 3] = [0xff, 0xff, 0xff];
const DEFAULT_ORDER: [&str; 22] = [
    "api",
    "fps",
    "fg_type",
    "fps_1pct",
    "fps_01pct",
    "cpu_temp",
    "cpu_freq",
    "cpu",
    "cpu_power",
    "gpu_temp",
    "gpu_freq",
    "gpu",
    "gpu_power",
    "memory",
    "memory_cap",
    "vram",
    "vram_cap",
    "igpu_power",
    "current_time",
    "run_time",
    "network",
    "disk",
];

/// 判断一个测量值是否可参与展示。
///
/// 返回：有限且非负时为 `true`；NaN、无穷与负数都视为缺测。
pub fn valid(value: f64) -> bool {
    value.is_finite() && value >= 0.0
}

/// 按占用率给出 OSD 颜色。
///
/// 参数：`value` 为百分比占用率。
/// 返回：缺测为黄；四舍五入后 ≤40 绿、≥80 红、其余黄。
/// 注意：先 round 再比较，保证与界面显示的整数百分比完全一致。
pub fn load_color(value: f64) -> [u8; 3] {
    if !valid(value) {
        return YELLOW;
    }
    let rounded = value.round();
    if rounded <= 40.0 {
        GREEN
    } else if rounded >= 80.0 {
        RED
    } else {
        YELLOW
    }
}
// The dashboard and OSD must round exactly the same VRAM percentage.
/// 计算显存占用百分比。
///
/// 参数：`used` 为已用字节数，`total` 为总容量字节数（均可缺失）。
/// 返回：任一缺失或总容量为 0 时返回 `None`，否则返回 0–100 的浮点百分比。
/// 注意：仪表盘与 OSD 必须共用本函数，避免两处四舍五入结果不一致。
pub fn vram_usage(used: Option<u64>, total: Option<u64>) -> Option<f64> {
    let total = total.filter(|total| *total > 0)?;
    Some(used? as f64 / total as f64 * 100.0)
}
/// 按帧率给出 OSD 颜色。
///
/// 参数：`value` 为帧率。
/// 返回：≤20 红、≥60 绿、其余黄。
pub fn fps_color(value: f64) -> [u8; 3] {
    if value <= 20.0 {
        RED
    } else if value >= 60.0 {
        GREEN
    } else {
        YELLOW
    }
}
/// 把占用率格式化成整数百分比文本。
///
/// 返回：合法且在 0–100 内返回 `"42%"` 形式；缺测或越界返回 `"--"`。
pub fn percentage(value: f32) -> String {
    if valid(value as f64) && value <= 100.0 {
        format!("{:.0}%", value.round())
    } else {
        "--".into()
    }
}
/// 把兆字节容量格式化成一位小数的 GB 文本。
///
/// 参数：`mb` 为容量（MB）。
/// 返回：形如 `"31.7G"` 的字符串。
pub fn gb(mb: u64) -> String {
    format!("{:.1}G", mb as f64 / 1024.0)
}
/// 把 KB/s 速率格式化成带单位的可读文本。
///
/// 参数：`kb` 为每秒千字节数。
/// 返回：缺测为 `"--"`；小于 1MB 用 KB/s，小于 1GB 用 MB/s，更大用 GB/s。
pub fn speed(kb: f64) -> String {
    if !valid(kb) {
        return "--".into();
    }
    if kb < 1024.0 {
        format!("{:.0} KB/s", kb.round())
    } else if kb < 1024.0 * 1024.0 {
        format!("{:.1} MB/s", kb / 1024.0)
    } else {
        format!("{:.2} GB/s", kb / 1024.0 / 1024.0)
    }
}
/// 把磁盘速率压缩成短单位文本（OSD 空间紧张时使用）。
///
/// 参数：`mb` 为每秒兆字节数。
/// 返回：小于 1MB/s 时用 `K` 后缀，否则用一位小数的 `M` 后缀。
fn disk_rate(mb: f64) -> String {
    if mb < 1.0 {
        format!("{:.0}K", (mb * 1024.0).round())
    } else {
        format!("{mb:.1}M")
    }
}

/// 优先显示实际显示帧统计；缺测时用目标进程的 Present 统计，不由 FG 配置选源。
pub fn frame_metric(key: &str, stats: &RealtimeStats) -> Option<f64> {
    if !stats.is_game_active {
        return None;
    }
    let candidates = match key {
        "fps" => [stats.fps_display, stats.fps_raw],
        "fps_1pct" => [stats.fps_display_1pct, stats.fps_1pct],
        "fps_01pct" => [stats.fps_display_01pct, stats.fps_01pct],
        _ => return None,
    };
    candidates
        .into_iter()
        .flatten()
        .find(|value| valid(*value) && *value > f64::EPSILON)
}

/// 把监控设置转换成 OSD 浮层的渲染配置。
///
/// 参数：`settings` 为当前监控设置（位置、字号、间距、不透明度、显示项）。
/// 返回：供 Win32 浮层使用的 `OverlayConfig`。
pub fn overlay_config(settings: &MonitorSettings) -> OverlayConfig {
    let position = match settings.position {
        MonitorPosition::TopCenter => OverlayPosition::TopCenter,
        MonitorPosition::BottomCenter => OverlayPosition::BottomCenter,
        MonitorPosition::TopLeft => OverlayPosition::TopLeft,
        MonitorPosition::TopRight => OverlayPosition::TopRight,
        MonitorPosition::BottomLeft => OverlayPosition::BottomLeft,
        MonitorPosition::BottomRight => OverlayPosition::BottomRight,
        MonitorPosition::LeftCenter => OverlayPosition::LeftCenter,
        MonitorPosition::RightCenter => OverlayPosition::RightCenter,
    };
    OverlayConfig {
        enabled: settings.enabled,
        position,
        font_size: settings.font_size,
        gap: settings.item_gap,
        opacity: settings.opacity,
        // 非游戏锚定整屏并紧贴屏幕顶部居中；游戏由调用方填入游戏窗口锚点。
        anchor: None,
        docked: true,
    }
}

/// 取监控项所属的“家族”名，用于把同一类项聚在一起。
///
/// 参数：`key` 为监控项键名（如 `cpu_temp`、`vram_cap`）。
/// 返回：家族名（`cpu`/`gpu`/`memory`/`vram`），无家族时返回键名本身。
fn family(key: &str) -> &str {
    if key.starts_with("cpu") {
        "cpu"
    } else if key.starts_with("gpu") {
        "gpu"
    } else if matches!(key, "memory" | "memory_cap") {
        "memory"
    } else if matches!(key, "vram" | "vram_cap") {
        "vram"
    } else {
        key
    }
}
/// 把分组键展开成它包含的细项键列表。
///
/// 参数：`key` 为可能的旧式分组键（`cpu`/`gpu`/`api`/`fps`/`memory`/`vram`/`network`/`disk`）。
/// 返回：对应细项切片；本身就是细项时返回 `None`。
/// 注意：用于兼容旧版配置里的“分组”顺序，迁移成逐项顺序。
fn expansion(key: &str) -> Option<&'static [&'static str]> {
    match key {
        "cpu" => Some(&["cpu", "cpu_temp", "cpu_freq", "cpu_power"]),
        "gpu" => Some(&["gpu", "gpu_temp", "gpu_freq", "gpu_power"]),
        "api" => Some(&["api", "fg_type"]),
        "fps" => Some(&["fps", "fps_1pct", "fps_01pct"]),
        "memory" => Some(&["memory", "memory_cap"]),
        "vram" => Some(&["vram", "vram_cap"]),
        "network" => Some(&["network"]),
        "disk" => Some(&["disk"]),
        _ => None,
    }
}
/// 把用户顺序整理成合法、完整、去重的监控项顺序。
///
/// 参数：`order` 为用户保存的顺序（可能含旧分组名、未知键或重复项）。
/// 返回：只含已知细项的完整顺序；缺失项按家族就近补入。
/// 注意：这是“弱序校验”——只负责补齐与剔除，不决定拖拽落点。
pub(crate) fn ordered_keys(order: &[String]) -> Vec<String> {
    let fine = order
        .iter()
        .any(|key| DEFAULT_ORDER.contains(&key.as_str()) && expansion(key).is_none());
    let mut result: Vec<String> = Vec::new();
    for value in order {
        let keys: Vec<&str> = if fine {
            if DEFAULT_ORDER.contains(&value.as_str()) {
                vec![value]
            } else {
                vec![]
            }
        } else {
            expansion(value).unwrap_or(&[]).to_vec()
        };
        for key in keys {
            if !result.iter().any(|existing| existing == key) {
                result.push(key.into());
            }
        }
    }
    for key in DEFAULT_ORDER {
        if result.iter().any(|existing| existing == key) {
            continue;
        }
        if let Some(at) = result
            .iter()
            .rposition(|existing| family(existing) == family(key))
        {
            result.insert(at + 1, key.into());
        } else {
            result.push(key.into());
        }
    }
    result
}
/// 查询某个监控项是否被用户打开。
///
/// 参数：`key` 为监控项键名，`settings` 为当前设置。
/// 返回：显示项开关为真时为 `true`；`fg_type` 恒为真（是否出值另由数据决定）。
fn is_enabled(key: &str, settings: &MonitorSettings) -> bool {
    let items = &settings.display_items;
    match key {
        "cpu" => items.cpu,
        "cpu_temp" => items.cpu_temp,
        "cpu_freq" => items.cpu_freq,
        "cpu_power" => items.cpu_power,
        "gpu" => items.gpu,
        "gpu_temp" => items.gpu_temp,
        "gpu_freq" => items.gpu_freq,
        "gpu_power" => items.gpu_power,
        "igpu_power" => items.igpu_power,
        "memory" => items.memory,
        "memory_cap" => items.memory_cap,
        "vram" => items.vram,
        "vram_cap" => items.vram_cap,
        "network" => items.network,
        "disk" => items.disk,
        "api" => items.api,
        "fps" => items.fps,
        "fps_1pct" => items.fps_1pct,
        "fps_01pct" => items.fps_01pct,
        "fg_type" => true,
        "current_time" => items.current_time,
        "run_time" => items.run_time,
        _ => false,
    }
}
/// 计算单个监控项的展示文本与颜色。
///
/// 参数：`key` 为监控项键名，`stats` 为本次采集样本。
/// 返回：有可展示值时为 `(文本, RGB)`，缺测时返回 `None`（OSD 不显示该项）。
/// 注意：缺测一律返回 `None`，绝不用 0 或绿色伪造“正常”。
fn item_value(key: &str, stats: &RealtimeStats) -> Option<(String, [u8; 3])> {
    let number = |value: Option<f64>, unit: &str, color: [u8; 3]| {
        value
            .filter(|value| valid(*value))
            .map(|value| (format!("{:.0}{unit}", value.round()), color))
    };
    if matches!(key, "fps" | "fps_1pct" | "fps_01pct") {
        return frame_metric(key, stats).map(|value| {
            let text = if value >= 1.0 {
                format!("{:.0}", value.round())
            } else {
                let digits = (-value.log10()).ceil().clamp(2.0, 12.0) as usize;
                format!("{value:.digits$}")
            };
            let shown = text.parse().unwrap_or(value);
            (text, fps_color(shown))
        });
    }
    match key {
        "cpu" => valid(stats.cpu_usage as f64).then(|| {
            (
                percentage(stats.cpu_usage),
                load_color(stats.cpu_usage as f64),
            )
        }),
        "cpu_temp" => stats
            .cpu_temp
            .filter(|v| valid(*v as f64))
            .map(|v| (format!("{:.0}°C", v.round()), load_color(v as f64))),
        "cpu_freq" => number(stats.cpu_frequency.map(|v| v as f64), " MHz", BLUE),
        "cpu_power" => number(stats.cpu_power.map(|v| v as f64), "W", BLUE),
        "gpu" => valid(stats.gpu_usage as f64).then(|| {
            (
                percentage(stats.gpu_usage),
                load_color(stats.gpu_usage as f64),
            )
        }),
        "gpu_temp" => stats
            .gpu_temp
            .filter(|v| valid(*v as f64))
            .map(|v| (format!("{:.0}°C", v.round()), load_color(v as f64))),
        "gpu_freq" => number(stats.gpu_clock.map(|v| v as f64), " MHz", BLUE),
        "gpu_power" => number(stats.gpu_power.map(|v| v as f64), "W", BLUE),
        "igpu_power" => number(stats.igpu_power.map(|v| v as f64), "W", BLUE),
        "memory" => valid(stats.memory_usage as f64).then(|| {
            (
                percentage(stats.memory_usage),
                load_color(stats.memory_usage as f64),
            )
        }),
        // 容量类也走负载变色：数值本身是「已用/总量」，但颜色按**占用率**判断，
        // 与同组的 `memory` / `vram` 保持一致。若按数值本身变色，8G/32G 这种
        // 绝对值永远落在同一档，失去意义。
        "memory_cap" if stats.memory_total > 0 => Some((
            format!("{}/{}", gb(stats.memory_used), gb(stats.memory_total)),
            load_color(stats.memory_usage as f64),
        )),
        "vram" => vram_usage(stats.vram_used, stats.vram_total)
            .map(|usage| (format!("{:.0}%", usage.round()), load_color(usage))),
        "vram_cap" => vram_usage(stats.vram_used, stats.vram_total).map(|usage| {
            (
                format!("{}/{}", gb(stats.vram_used.unwrap_or_default()), gb(stats.vram_total.unwrap_or_default())),
                load_color(usage),
            )
        }),
        // 硬盘与网络是**速率**而非占用率，没有统一标尺可以判断「高不高」：
        // 同样 500 MB/s，SATA 盘已满载而 NVMe 盘只是轻载；网络速率同理取决于带宽。
        // 强行套阈值会让红色出现在正常拷贝文件的时候，反而误导。
        // 因此固定用蓝色，与 `CPU频率` / `GPU频率` 等「只陈述事实、不做判断」的指标一致。
        "network" if valid(stats.network_stats.download_rate) => Some((
            format!("↓{}", speed(stats.network_stats.download_rate)),
            BLUE,
        )),
        "disk" => match (stats.disk_read_rate, stats.disk_write_rate) {
            (Some(read), Some(write)) if valid(read) && valid(write) => Some((
                format!("↓{} ↑{}", disk_rate(read), disk_rate(write)),
                BLUE,
            )),
            _ => None,
        },
        "api" if stats.is_game_active => stats
            .graphics_api
            .as_ref()
            .filter(|v| !v.trim().is_empty())
            .map(|api| {
                (
                    (match api.as_str() {
                        "DX9" => "D3D9",
                        "DX11" => "D3D11",
                        "DX12" => "D3D12",
                        "OpenGL" => "GL",
                        "Vulkan" => "VULKAN",
                        other => other,
                    })
                    .into(),
                    // 用户指定：渲染模式后的 API 值（D3D11 等）用红色。
                    RED,
                )
            }),
        // 配置与 DLL 线索不触发此项。真实采集只在确认当前显示帧类型时填入值。
        "fg_type" if stats.is_game_active => stats
            .fg_type
            .as_ref()
            .filter(|label| !label.trim().is_empty())
            .cloned()
            .map(|label| (label, BLUE)),
        "current_time" if stats.is_game_active && stats.timestamp > 0 => Local
            .timestamp_millis_opt(stats.timestamp)
            .single()
            .map(|time| (time.format("%H:%M:%S").to_string(), BLUE)),
        "run_time" if stats.is_game_active => {
            let total = stats.run_time_seconds;
            Some((
                format!(
                    "{:02}:{:02}:{:02}",
                    total / 3600,
                    total / 60 % 60,
                    total % 60
                ),
                BLUE,
            ))
        }
        _ => None,
    }
}
/// 取监控项在 OSD 上显示的中文/英文短标签。
///
/// 参数：`key` 为监控项键名。
/// 返回：固定标签文本；未知键返回空串。
fn label(key: &str) -> &str {
    match family(key) {
        "cpu" => "CPU",
        "gpu" => "GPU",
        "memory" => "内存",
        "vram" => "显存",
        "api" => "渲染模式",
        "fps" => "FPS",
        "fps_1pct" => "1% Low",
        "fps_01pct" => "0.1% Low",
        "fg_type" => "帧生成类型",
        "igpu_power" => "集显功耗",
        "network" => "网络",
        "disk" => "硬盘",
        "current_time" => "当前时间",
        "run_time" => "运行时长",
        _ => "",
    }
}

/// 判断样本是否仍然新鲜可用。
///
/// 参数：`stats` 为样本，`refresh_interval` 为刷新周期（毫秒），`now_ms` 为当前时间戳。
/// 返回：样本时间在合理窗口内（至少 3 个刷新周期且不少于 3 秒）时为 `true`。
/// 注意：时间戳为 0（未采集）或来自未来的一律判为不新鲜，避免显示过期/错位数据。
pub fn snapshot_is_fresh(stats: &RealtimeStats, refresh_interval: u32, now_ms: i64) -> bool {
    let max_age = (refresh_interval as i64 * 3).max(3000);
    stats.timestamp > 0 && now_ms >= stats.timestamp && now_ms - stats.timestamp <= max_age
}

/// 把一次样本渲染成 OSD 帧（行 + 分段块边界）。
///
/// 参数：`stats` 为样本，`settings` 为当前设置，`now_ms` 为当前时间戳。
/// 返回：可直接交给浮层绘制的 `OsdFrame`；无任何可显示项时为空帧（浮层随之隐藏）。
pub fn osd_frame(stats: &RealtimeStats, settings: &MonitorSettings, now_ms: i64) -> OsdFrame {
    let mut frame = OsdFrame::default();
    for blocks in osd_blocks(stats, settings, now_ms) {
        let mut row = Vec::new();
        let mut starts = Vec::new();
        for block in blocks {
            starts.push(row.len());
            row.extend(block);
        }
        frame.rows.push(row);
        frame.block_starts.push(starts);
    }
    frame
}

/// Family blocks stay together when a preview wraps, just like .monitor-block.
/// The native OSD records these same boundaries without changing metric policy.
pub fn osd_blocks(
    stats: &RealtimeStats,
    settings: &MonitorSettings,
    now_ms: i64,
) -> Vec<Vec<Vec<OsdSegment>>> {
    if !snapshot_is_fresh(stats, settings.refresh_interval, now_ms) {
        return Vec::new();
    }
    let mut rows: BTreeMap<u8, Vec<(String, String, [u8; 3])>> = BTreeMap::new();
    for key in ordered_keys(&settings.item_order) {
        if !is_enabled(&key, settings) {
            continue;
        }
        if let Some((value, color)) = item_value(&key, stats) {
            let row = settings
                .item_rows
                .get(&key)
                .copied()
                .filter(|r| (1..=5).contains(r))
                .unwrap_or(1);
            rows.entry(row).or_default().push((key, value, color));
        }
    }
    rows.into_values()
        .map(|items| {
            let mut blocks: Vec<Vec<OsdSegment>> = Vec::new();
            let mut previous = String::new();
            for (key, text, color) in items {
                let current = family(&key);
                if current != previous || blocks.is_empty() {
                    blocks.push(vec![OsdSegment {
                        text: label(&key).into(),
                        // 只有 FPS 的标签保留绿色强调；渲染模式是中性的，
                        // 标签也跟着值一起用 WHITE。
                        color: if key.as_str() == "fps" {
                            GREEN
                        } else {
                            WHITE
                        },
                    }]);
                }
                blocks.last_mut().unwrap().push(OsdSegment { text, color });
                previous = current.into();
            }
            blocks
        })
        .filter(|row| !row.is_empty())
        .collect()
}

#[cfg(test)]
pub fn fixture_stats() -> RealtimeStats {
    use crate::hardware::types::NetworkStats;
    RealtimeStats {
        cpu_usage: 10.0,
        cpu_temp: None,
        cpu_frequency: None,
        cpu_power: None,
        gpu_usage: 20.0,
        gpu_temp: None,
        gpu_clock: None,
        gpu_power: None,
        igpu_power: None,
        vram_used: None,
        vram_total: None,
        memory_usage: 30.0,
        memory_used: 3072,
        memory_total: 10240,
        network_stats: NetworkStats {
            download_rate: 0.0,
            upload_rate: 0.0,
            latency: None,
        },
        disk_read_rate: None,
        disk_write_rate: None,
        is_game_active: false,
        desktop_active: false,
        foreground_pid: None,
        game_pid: None,
        fps: None,
        fps_raw: None,
        raw_frame_source: None,
        fps_1pct: None,
        fps_01pct: None,
        frame_time: None,
        fps_display: None,
        fps_display_1pct: None,
        fps_display_01pct: None,
        frame_time_display: None,
        display_source: None,
        display_status: "idle".into(),
        display_error: None,
        graphics_api: None,
        fg_enabled: None,
        fg_type: None,
        run_time_seconds: 0,
        timestamp: 1000,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn load_boundaries_match_display_rounding() {
        assert_eq!(load_color(40.4), GREEN);
        assert_eq!(load_color(40.5), YELLOW);
        assert_eq!(load_color(79.5), RED);
        assert_eq!(load_color(f64::NAN), YELLOW);
    }
    #[test]
    fn zero_is_valid_but_missing_and_nan_are_not_fps() {
        assert_eq!(percentage(0.0), "0%");
        assert_eq!(percentage(f32::NAN), "--");
        let mut stats = fixture_stats();
        stats.is_game_active = true;
        stats.fps_raw = Some(0.0);
        assert_eq!(frame_metric("fps", &stats), None);
        stats.fps_raw = Some(f64::NAN);
        assert_eq!(frame_metric("fps", &stats), None);
    }
    #[test]
    fn fps_prefers_display_metrics_without_using_fg_configuration() {
        let mut stats = fixture_stats();
        stats.is_game_active = true;
        stats.fg_enabled = Some(true);
        stats.raw_frame_source = Some("pid-present".into());
        stats.fps_raw = Some(120.0);
        stats.fps_1pct = Some(90.0);
        stats.fps_01pct = Some(70.0);
        stats.fps_display = Some(f64::NAN);
        assert_eq!(frame_metric("fps", &stats), Some(120.0));
        assert_eq!(frame_metric("fps_1pct", &stats), Some(90.0));
        assert_eq!(frame_metric("fps_01pct", &stats), Some(70.0));
        stats.fps_display = Some(118.0);
        stats.fps_display_1pct = Some(80.0);
        stats.fps_display_01pct = Some(65.0);
        assert_eq!(frame_metric("fps", &stats), Some(118.0));
        assert_eq!(frame_metric("fps_1pct", &stats), Some(80.0));
        assert_eq!(frame_metric("fps_01pct", &stats), Some(65.0));
    }

    #[test]
    fn fg_osd_shows_measured_type_but_not_configuration_by_itself() {
        let mut stats = fixture_stats();
        stats.is_game_active = true;
        stats.game_pid = Some(42);
        stats.fg_enabled = Some(true);
        assert_eq!(item_value("fg_type", &stats), None);
        stats.fg_enabled = None;
        stats.fg_type = Some("Intel XeSS-FG".into());
        assert_eq!(item_value("fg_type", &stats), Some(("Intel XeSS-FG".into(), BLUE)));
        stats.is_game_active = false;
        assert_eq!(item_value("fg_type", &stats), None);
    }
    #[test]
    fn desktop_never_exposes_stale_game_metrics() {
        let mut stats = fixture_stats();
        stats.fps_raw = Some(144.0);
        stats.graphics_api = Some("DX12".into());
        assert_eq!(frame_metric("fps", &stats), None);
        assert!(item_value("api", &stats).is_none());
    }
    #[test]
    fn game_window_exposes_the_graphics_api_and_desktop_does_not() {
        // 渲染模式字段的门控必须双向成立。旧测试只断言了桌面态为 None，
        // 于是"游戏态也返回 None"这种把字段彻底弄没的回归能全绿通过——
        // 那正是用户报的"渲染模式进游戏就消失"。
        let mut stats = fixture_stats();
        stats.graphics_api = Some("DX12".into());
        // 桌面：有值也不许露出（避免残留）。
        stats.is_game_active = false;
        assert!(item_value("api", &stats).is_none());
        // 游戏：必须露出，且把驱动名归一成显示名；API 值按用户要求为红色。
        stats.is_game_active = true;
        assert_eq!(item_value("api", &stats), Some(("D3D12".into(), RED)));
        // 游戏但采集不到 API：不显示空字段。
        stats.graphics_api = None;
        assert!(item_value("api", &stats).is_none());
        // 游戏但 API 是空白：同样不显示。
        stats.graphics_api = Some("   ".into());
        assert!(item_value("api", &stats).is_none());
    }
    #[test]
    fn api_value_is_red_and_fg_type_is_blue() {
        // 用户指定：渲染模式后的 API 值用红色，帧生成类型后的值用蓝色，
        // 两块的中文标签仍用 WHITE，值不再跟标签同色。
        let mut stats = fixture_stats();
        stats.is_game_active = true;
        stats.graphics_api = Some("DX11".into());
        stats.fg_enabled = Some(true);
        stats.fg_type = Some("XeSS FG".into());
        let mut settings = MonitorSettings {
            item_order: vec!["api".into(), "fg_type".into()],
            ..Default::default()
        };
        settings.display_items.api = true;
        settings.display_items.fg_type = true;
        let frame = osd_frame(&stats, &settings, 1000);
        let row = &frame.rows[0];
        let find = |text: &str| row.iter().find(|s| s.text == text).map(|s| s.color);
        assert_eq!(find("渲染模式"), Some(WHITE), "API label stays white");
        assert_eq!(find("D3D11"), Some(RED), "API value must be red");
        assert_eq!(find("帧生成类型"), Some(WHITE), "FG label stays white");
        assert_eq!(find("XeSS FG"), Some(BLUE), "FG value must be blue");
    }
    #[test]
    fn clock_values_are_blue() {
        let mut stats = fixture_stats();
        stats.is_game_active = true;
        stats.timestamp = 1_700_000_000_000;
        stats.run_time_seconds = 771;
        let mut settings = MonitorSettings {
            item_order: vec!["current_time".into(), "run_time".into()],
            ..Default::default()
        };
        settings.display_items.current_time = true;
        settings.display_items.run_time = true;
        let frame = osd_frame(&stats, &settings, stats.timestamp);
        let row = &frame.rows[0];
        assert_eq!(row[0].text.as_str(), "当前时间");
        assert_eq!(row[1].color, BLUE, "current time must be blue");
        assert_eq!(row[2].text.as_str(), "运行时长");
        assert_eq!(row[3].text.as_str(), "00:12:51");
        assert_eq!(row[3].color, BLUE, "run time must be blue");
    }
    #[test]
    fn deleted_raw_frame_keys_do_not_return() {
        let settings = MonitorSettings {
            item_order: vec!["fps_raw".into(), "frame_time".into()],
            ..Default::default()
        };
        let keys = ordered_keys(&settings.item_order);
        assert!(!keys
            .iter()
            .any(|key| key == "fps_raw" || key == "frame_time"));
    }
    #[test]
    fn fine_order_and_rows_keep_user_choices() {
        let mut settings = MonitorSettings {
            item_order: vec!["gpu_temp".into(), "cpu".into()],
            ..Default::default()
        };
        settings.item_rows.insert("cpu".into(), 2);
        let keys = ordered_keys(&settings.item_order);
        assert_eq!(keys[0], "gpu_temp");
        let frame = osd_frame(&fixture_stats(), &settings, 1000);
        assert_eq!(frame.rows.len(), 2);
    }
    #[test]
    fn native_frame_keeps_preview_family_boundaries_labels_and_colors() {
        let mut stats = fixture_stats();
        stats.cpu_temp = Some(55.0);
        stats.cpu_frequency = Some(3900);
        stats.cpu_power = Some(35.0);
        stats.gpu_temp = Some(45.0);
        stats.gpu_clock = Some(2100);
        stats.gpu_power = Some(80.0);
        let mut settings = MonitorSettings::default();
        settings.item_rows.clear();
        settings.item_order = [
            "cpu_temp",
            "cpu_freq",
            "cpu",
            "cpu_power",
            "gpu_temp",
            "gpu_freq",
            "gpu",
            "gpu_power",
            "memory",
            "memory_cap",
        ]
        .into_iter()
        .map(str::to_string)
        .collect();
        settings.display_items.cpu = true;
        settings.display_items.cpu_temp = true;
        settings.display_items.cpu_freq = true;
        settings.display_items.cpu_power = true;
        settings.display_items.gpu = true;
        settings.display_items.gpu_temp = true;
        settings.display_items.gpu_freq = true;
        settings.display_items.gpu_power = true;
        settings.display_items.memory = true;
        settings.display_items.memory_cap = true;
        for key in ["gpu_temp", "gpu_freq", "gpu", "gpu_power"] {
            settings.item_rows.insert(key.into(), 3);
        }
        let blocks = osd_blocks(&stats, &settings, 1000);
        let frame = osd_frame(&stats, &settings, 1000);
        assert_eq!(frame.rows.len(), blocks.len());
        assert_eq!(frame.block_starts.len(), blocks.len());
        assert_eq!(
            frame.rows[0][..5]
                .iter()
                .map(|segment| (segment.text.as_str(), segment.color))
                .collect::<Vec<_>>(),
            vec![
                ("CPU", WHITE),
                ("55°C", YELLOW),
                ("3900 MHz", BLUE),
                ("10%", GREEN),
                ("35W", BLUE),
            ]
        );
        assert_eq!(&frame.block_starts[0][..2], &[0, 5]);
        for ((row, starts), blocks) in frame.rows.iter().zip(&frame.block_starts).zip(blocks) {
            let mut offset = 0;
            assert_eq!(starts.len(), blocks.len());
            for (start, block) in starts.iter().zip(blocks) {
                assert_eq!(*start, offset);
                assert!(
                    block.len() >= 2,
                    "a family always starts with its existing label"
                );
                for (actual, expected) in row[offset..offset + block.len()].iter().zip(&block) {
                    assert_eq!(actual.text, expected.text);
                    assert_eq!(actual.color, expected.color);
                }
                offset += block.len();
            }
            assert_eq!(
                offset,
                row.len(),
                "flattening must not drop or duplicate segments"
            );
        }
    }

    #[test]
    fn old_group_order_expands_and_unknown_keys_are_ignored() {
        let keys = ordered_keys(&["gpu".into(), "cpu".into(), "unknown".into()]);
        assert_eq!(&keys[..4], &["gpu", "gpu_temp", "gpu_freq", "gpu_power"]);
        assert!(!keys.iter().any(|key| key == "unknown"));
    }
    #[test]
    fn missing_hardware_metrics_do_not_become_green_zero_values() {
        let stats = fixture_stats();
        assert!(item_value("cpu_temp", &stats).is_none());
        assert!(item_value("gpu_power", &stats).is_none());
    }
    #[test]
    fn stale_or_future_snapshot_clears_osd() {
        let settings = MonitorSettings::default();
        let stats = fixture_stats();
        assert!(osd_frame(&stats, &settings, 6000).rows.is_empty());
        assert!(osd_frame(&stats, &settings, 6000).block_starts.is_empty());
        assert!(osd_frame(&stats, &settings, 999).rows.is_empty());
        assert!(osd_frame(&stats, &settings, 999).block_starts.is_empty());
        assert!(!osd_frame(&stats, &settings, 1000).rows.is_empty());
    }
    #[test]
    fn vram_requires_nonzero_capacity() {
        let mut stats = fixture_stats();
        stats.vram_used = Some(10);
        stats.vram_total = Some(0);
        assert!(item_value("vram", &stats).is_none());
        assert!(item_value("vram_cap", &stats).is_none());
    }

    #[test]
    fn capacity_items_colour_by_usage_not_by_absolute_value() {
        // 容量类（`内存容量` / `显存容量`）显示的是「已用/总量」，但颜色必须按
        // **占用率**判断，与同组的 `memory` / `vram` 一致。若按数值本身变色，
        // `8.0G/32.0G` 这种绝对值会永远落在同一档，变色就失去意义。
        let mut stats = fixture_stats();

        // 内存：30% 用量 → 绿。注意 `gb()` 的入参是 **MB**（`mb as f64 / 1024.0`）。
        stats.memory_used = 3 * 1024;
        stats.memory_total = 10 * 1024;
        stats.memory_usage = 30.0;
        let (text, colour) = item_value("memory_cap", &stats).expect("memory_cap present");
        assert_eq!(text, "3.0G/10.0G");
        assert_eq!(colour, GREEN, "30% usage must be green");
        // 同一个 `used` 只改用量比例，颜色必须跟着变，证明判据是占用率。
        stats.memory_usage = 85.0;
        assert_eq!(
            item_value("memory_cap", &stats).expect("present").1,
            RED,
            "85% usage must be red even though the displayed total is unchanged"
        );

        // 显存：占用率由 used/total 现算，不依赖上游的百分比字段。同样是 MB。
        stats.vram_used = Some(2 * 1024);
        stats.vram_total = Some(8 * 1024);
        let (text, colour) = item_value("vram_cap", &stats).expect("vram_cap present");
        assert_eq!(text, "2.0G/8.0G");
        assert_eq!(colour, GREEN, "25% vram usage must be green");
        stats.vram_used = Some(7 * 1024);
        assert_eq!(
            item_value("vram_cap", &stats).expect("present").1,
            RED,
            "87.5% vram usage must be red"
        );

        // 阈值边界与 load_color 保持一致（取整后 <=40 绿、>=80 红）。
        stats.vram_used = Some(4 * 1024);
        assert_eq!(
            item_value("vram_cap", &stats).expect("present").1,
            YELLOW,
            "50% vram usage must be yellow"
        );
    }
}
