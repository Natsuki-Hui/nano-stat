//! Isolated native-prototype settings. Never writes the installed NanoStat config.
use crate::hardware::types::{MonitorPosition, MonitorSettings};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);
pub const REFRESH_INTERVALS: [u32; 4] = [500, 1000, 2000, 5000];

pub struct SettingsStore {
    pub path: PathBuf,
    pub current: MonitorSettings,
}

impl SettingsStore {
    /// 从配置目录载入设置。
    ///
    /// 参数：`directory` 为本实例的配置目录，文件固定为其中的 `settings.json`。
    /// 返回：`(存储实例, 可选警告文本)`；文件缺失不算警告，解析失败会给出警告并保留原文件。
    /// 注意：本函数只读，不会创建或改写文件；载入后会做一次迁移与范围归一。
    pub fn open(directory: &Path) -> (Self, Option<String>) {
        let path = directory.join("settings.json");
        match fs::read_to_string(&path) {
            Ok(text) => match serde_json::from_str::<MonitorSettings>(&text) {
                Ok(mut settings) => {
                    settings.migrate_style();
                    let settings = normalize(settings);
                    (
                        Self {
                            path,
                            current: settings,
                        },
                        None,
                    )
                }
                Err(error) => (
                    Self {
                        path,
                        current: MonitorSettings::default(),
                    },
                    Some(format!("验证版配置无法解析，原文件未覆盖：{error}")),
                ),
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => (
                Self {
                    path,
                    current: MonitorSettings::default(),
                },
                None,
            ),
            Err(error) => (
                Self {
                    path,
                    current: MonitorSettings::default(),
                },
                Some(format!("验证版配置读取失败：{error}")),
            ),
        }
    }

    /// Persist first; only then publish the new settings to the running renderer.
    pub fn commit(&mut self, candidate: MonitorSettings) -> Result<(), String> {
        let candidate = normalize(candidate);
        save_atomic(&self.path, &candidate)?;
        self.current = candidate;
        Ok(())
    }
}

/// 把设置里的数值收敛到界面允许的范围。
///
/// 参数：`settings` 为待归一化的设置。
/// 返回：字号 10–20、间距 ≤20、不透明度 20–100、刷新周期必须是预设值、行号限 1–5。
/// 注意：只修正越界值，不清空用户的其它选择（显示项、顺序、位置等保持不变）。
pub fn normalize(mut settings: MonitorSettings) -> MonitorSettings {
    settings.font_size = settings.font_size.clamp(10, crate::osd::MAX_FONT_SIZE);
    settings.item_gap = settings.item_gap.min(20);
    settings.opacity = settings.opacity.clamp(20, 100);
    if !REFRESH_INTERVALS.contains(&settings.refresh_interval) {
        settings.refresh_interval = 1000;
    }
    settings.item_rows.retain(|_, row| (1..=5).contains(row));
    settings
}

/// 以“临时文件 + 原子改名”的方式保存设置。
///
/// 参数：`path` 必须是名为 `settings.json` 的本实例配置文件，`settings` 为待写入内容。
/// 返回：成功为 `Ok`；文件名不符、目录不可用或写入/改名失败时返回中文错误文本。
/// 副作用：会创建配置目录与临时文件，成功后原子替换目标文件。
/// 注意：只删除自己 `create_new` 出来的临时文件，绝不删除目标文件本身。
fn save_atomic(path: &Path, settings: &MonitorSettings) -> Result<(), String> {
    if path.file_name().and_then(|name| name.to_str()) != Some("settings.json") {
        return Err("拒绝写入非验证版设置文件".into());
    }
    let parent = path.parent().ok_or("设置路径没有父目录")?;
    fs::create_dir_all(parent).map_err(|e| format!("无法创建验证版配置目录：{e}"))?;
    // Resolve the owned parent before the replacing rename. The temporary file is
    // exclusively created in this same parent; no unverified computed path is removed.
    let resolved_parent =
        fs::canonicalize(parent).map_err(|e| format!("无法确认验证版配置目录：{e}"))?;
    let destination = resolved_parent.join("settings.json");
    let temporary = resolved_parent.join(format!(
        ".settings-{}-{}.tmp",
        std::process::id(),
        TEMP_COUNTER.fetch_add(1, Ordering::Relaxed),
    ));
    let bytes = serde_json::to_vec_pretty(settings).map_err(|e| format!("配置序列化失败：{e}"))?;
    let mut owns_temporary = false;
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
            .map_err(|e| format!("无法建立验证版配置临时文件：{e}"))?;
        owns_temporary = true;
        file.write_all(&bytes)
            .map_err(|e| format!("配置写入失败：{e}"))?;
        file.sync_all().map_err(|e| format!("配置同步失败：{e}"))?;
        drop(file);
        fs::rename(&temporary, &destination).map_err(|e| format!("配置原子替换失败：{e}"))?;
        Ok(())
    })();
    if result.is_err() && owns_temporary && temporary.parent() == Some(resolved_parent.as_path()) {
        // This is exclusively our create_new temporary file, never the destination.
        let _ = fs::remove_file(&temporary);
    }
    result
}

/// 把九宫格位置枚举转成界面用的索引。
///
/// 返回：0 顶部居中、1 底部居中、2 左上、3 右上、4 左下、5 右下、6 左侧居中、7 右侧居中。
/// 注意：索引顺序与 `MonitorData.position` 的约定必须保持一致。
pub fn position_index(position: &MonitorPosition) -> i32 {
    match position {
        MonitorPosition::TopCenter => 0,
        MonitorPosition::BottomCenter => 1,
        MonitorPosition::TopLeft => 2,
        MonitorPosition::TopRight => 3,
        MonitorPosition::BottomLeft => 4,
        MonitorPosition::BottomRight => 5,
        MonitorPosition::LeftCenter => 6,
        MonitorPosition::RightCenter => 7,
    }
}

/// 把界面索引还原成九宫格位置枚举。
///
/// 参数：`index` 为界面传来的位置索引。
/// 返回：对应位置；越界或非法值一律退回顶部居中，绝不 panic。
pub fn position_from_index(index: i32) -> MonitorPosition {
    match index {
        1 => MonitorPosition::BottomCenter,
        2 => MonitorPosition::TopLeft,
        3 => MonitorPosition::TopRight,
        4 => MonitorPosition::BottomLeft,
        5 => MonitorPosition::BottomRight,
        6 => MonitorPosition::LeftCenter,
        7 => MonitorPosition::RightCenter,
        _ => MonitorPosition::TopCenter,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Fixture(PathBuf);
    impl Fixture {
        /// 在系统临时目录创建本次测试独占的配置目录。
        ///
        /// 名字由进程号 + 全局自增序号 + 纳秒时间戳组成：只用纳秒时间戳时，同一
        /// 进程内连续创建仍可能撞到同一纳秒（Windows 时间戳分辨率较粗），
        /// `create_dir` 就会因目录已存在而失败，表现为与本用例无关的偶发红灯。
        fn new() -> Self {
            static SEQUENCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let path = std::env::temp_dir().join(format!(
                "nanostat-native-settings-{}-{}-{}",
                std::process::id(),
                SEQUENCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
            ));
            fs::create_dir(&path).unwrap();
            Self(fs::canonicalize(path).unwrap())
        }
    }
    impl Drop for Fixture {
        /// 只删除名字符合测试前缀、且父目录确为系统临时目录的目录，避免误删用户文件。
        fn drop(&mut self) {
            let owned_name = self.0.file_name().unwrap().to_string_lossy();
            if owned_name.starts_with("nanostat-native-settings-")
                && self.0.parent() == fs::canonicalize(std::env::temp_dir()).ok().as_deref()
            {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
    }
    /// 配置缺失时必须得到默认值，且不得凭空创建配置文件。
    #[test]
    fn missing_settings_are_defaults_and_do_not_write() {
        let fixture = Fixture::new();
        let (store, warning) = SettingsStore::open(&fixture.0);
        assert!(warning.is_none());
        assert_eq!(store.current.item_gap, 10);
        assert!(!store.path.exists());
    }
    /// 提交后重新载入，顺序、行分配与显示项都必须完整保留。
    #[test]
    fn commit_round_trips_order_rows_and_display_choices() {
        let fixture = Fixture::new();
        let (mut store, _) = SettingsStore::open(&fixture.0);
        let mut candidate = store.current.clone();
        candidate.item_order = vec!["gpu_temp".into(), "cpu".into()];
        candidate.item_rows.insert("cpu".into(), 2);
        candidate.display_items.cpu_temp = true;
        candidate.enabled = true;
        candidate.font_size = 17;
        store.commit(candidate).unwrap();
        let (reopened, warning) = SettingsStore::open(&fixture.0);
        assert!(warning.is_none());
        assert_eq!(reopened.current.item_order, ["gpu_temp", "cpu"]);
        assert_eq!(reopened.current.item_rows.get("cpu"), Some(&2));
        assert!(reopened.current.display_items.cpu_temp);
        assert_eq!(reopened.current.font_size, 17);
        assert!(reopened.current.enabled);
    }
    /// 重复提交只应改写本实例的设置文件，不能影响其它文件。
    #[test]
    fn repeated_commit_replaces_only_owned_settings() {
        let fixture = Fixture::new();
        let sentinel = fixture.0.join("original-sentinel.txt");
        fs::write(&sentinel, "do not change").unwrap();
        let (mut store, _) = SettingsStore::open(&fixture.0);
        store.commit(store.current.clone()).unwrap();
        let mut second = store.current.clone();
        second.font_size = 20;
        store.commit(second).unwrap();
        assert_eq!(fs::read_to_string(&sentinel).unwrap(), "do not change");
        assert_eq!(SettingsStore::open(&fixture.0).0.current.font_size, 20);
    }
    /// 配置损坏时只报警告，原文件必须原样保留、不被覆盖。
    #[test]
    fn malformed_settings_remain_untouched_on_open() {
        let fixture = Fixture::new();
        fs::write(fixture.0.join("settings.json"), "invalid-json").unwrap();
        let (_, warning) = SettingsStore::open(&fixture.0);
        assert!(warning.unwrap().contains("原文件未覆盖"));
        assert_eq!(
            fs::read_to_string(fixture.0.join("settings.json")).unwrap(),
            "invalid-json"
        );
    }
    /// 保存失败时不得把候选设置发布成当前生效值。
    #[test]
    fn failed_commit_does_not_publish_candidate() {
        let fixture = Fixture::new();
        let bad_parent = fixture.0.join("not-a-directory");
        fs::write(&bad_parent, "sentinel").unwrap();
        let (mut store, _) = SettingsStore::open(&bad_parent);
        let mut candidate = store.current.clone();
        candidate.enabled = true;
        assert!(store.commit(candidate).is_err());
        assert!(!store.current.enabled);
        assert_eq!(fs::read_to_string(bad_parent).unwrap(), "sentinel");
    }
    /// 归一化只收敛越界数值，不得重置用户已选的项目与顺序。
    #[test]
    fn native_controls_normalize_ranges_without_resetting_choices() {
        let mut candidate = MonitorSettings::default();
        candidate.font_size = 250;
        candidate.item_gap = 255;
        candidate.opacity = 0;
        candidate.refresh_interval = 3;
        candidate.display_items.gpu = false;
        candidate.item_rows.insert("cpu".into(), 9);
        let value = normalize(candidate);
        assert_eq!(
            (
                value.font_size,
                value.item_gap,
                value.opacity,
                value.refresh_interval
            ),
            (20, 20, 20, 1000)
        );
        assert!(!value.display_items.gpu);
        assert!(!value.item_rows.contains_key("cpu"));
    }
    /// 八种 OSD 位置都要能与界面索引一一往返。
    #[test]
    fn all_eight_positions_round_trip() {
        for index in 0..8 {
            assert_eq!(position_index(&position_from_index(index)), index);
        }
    }
}
