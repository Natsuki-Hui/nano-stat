//! 存储卡片的实时容量采样。
//!
//! 每秒重新枚举系统磁盘，把各分区的已用容量与占用比例回填到界面；
//! 与 `overview()` 的首次快照使用同一套字段口径。

use sysinfo::Disks;

/// 单个磁盘分区的实时容量数据。
pub struct LiveDisk {
    pub name: String,
    pub mount: String,
    pub kind: String,
    pub total: f64,
    pub used: f64,
    pub available: f64,
    pub usage: f32,
}

/// 采样当前所有磁盘分区的容量。
///
/// 返回：按系统枚举顺序排列的磁盘列表；容量单位为 GB，占用率为百分比。
pub fn sample() -> Vec<LiveDisk> {
    let disks = Disks::new_with_refreshed_list();
    disks
        .iter()
        .map(|disk| {
            let total_bytes = disk.total_space();
            let available_bytes = disk.available_space();
            let used_bytes = total_bytes.saturating_sub(available_bytes);
            let gib = 1024.0 * 1024.0 * 1024.0;
            let total = total_bytes as f64 / gib;
            let used = used_bytes as f64 / gib;
            let available = available_bytes as f64 / gib;
            let usage = if total > 0.0 {
                (used / total * 100.0) as f32
            } else {
                0.0
            };
            let kind = if disk.is_removable() {
                "Removable".to_string()
            } else {
                match disk.kind() {
                    sysinfo::DiskKind::SSD => "SSD".to_string(),
                    sysinfo::DiskKind::HDD => "HDD".to_string(),
                    _ => "Unknown".to_string(),
                }
            };
            let mount = disk.mount_point().to_string_lossy().to_string();
            let name = disk.name().to_string_lossy().to_string();
            LiveDisk {
                name: if name.is_empty() { mount.clone() } else { name },
                mount,
                kind,
                total,
                used,
                available,
                usage,
            }
        })
        .collect()
}