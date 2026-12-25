//! Isolated native-prototype settings. Never writes the installed NanoStat config.
use crate::hardware::types::{
    normalize_exe_stem, normalize_game_path, MonitorPosition, MonitorSettings, OsdScope,
    STYLE_VERSION,
};
use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);
pub const REFRESH_INTERVALS: [u32; 4] = [500, 1000, 2000, 5000];

// Publication lock order: active -> latest (copy, then release) -> OSD sender.
// No UI callback/property setter may run while either mutex is held.
/// 在生效设置锁内执行一次发布：可选替换设置，再以一致的快照完成下游动作。
///
/// 所有读取/更新 `active` 的路径（编辑器、采样线程、清理路径）都必须经过本函数，
/// 以维持 `active -> latest -> OSD sender` 的锁序并避免重复实现。
pub(crate) fn publish_settings<T>(
    active: &Mutex<MonitorSettings>,
    replacement: Option<MonitorSettings>,
    publish: impl FnOnce(&MonitorSettings) -> T,
) -> T {
    let mut current = active.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(replacement) = replacement {
        *current = replacement;
    }
    publish(&current)
}

pub struct SettingsStore {
    pub path: PathBuf,
    pub current: MonitorSettings,
    // Session-local protection; never serialized into the existing settings schema.
    read_only_reason: Option<String>,
}

/// Read the version independently: a newer schema may not deserialize as MonitorSettings.
#[derive(serde::Deserialize)]
struct StyleVersionHeader {
    #[serde(default)]
    style_version: u64,
}

impl SettingsStore {
    /// 从配置目录载入设置。
    ///
    /// 参数：`directory` 为本实例的配置目录，文件固定为其中的 `settings.json`。
    /// 返回：`(存储实例, 可选警告文本)`；文件缺失不算警告，解析失败会给出警告并保留原文件。
    /// 注意：本函数只读，不会创建或改写文件；已知版本照常迁移与归一，未来版本禁止提交。
    pub fn open(directory: &Path) -> (Self, Option<String>) {
        let path = directory.join("settings.json");
        match fs::read_to_string(&path) {
            Ok(text) => {
                // Check before the full schema: newer fields/types must not bypass protection.
                if let Ok(header) = serde_json::from_str::<StyleVersionHeader>(&text) {
                    if header.style_version > u64::from(STYLE_VERSION) {
                        let reason = format!(
                            "配置样式版本 {} 高于当前支持版本 {}，已启用只读保护，原文件未覆盖；请使用新版程序修改。",
                            header.style_version, STYLE_VERSION
                        );
                        let current = serde_json::from_str::<MonitorSettings>(&text)
                            .map(normalize)
                            .unwrap_or_default();
                        return (
                            Self {
                                path,
                                current,
                                read_only_reason: Some(reason.clone()),
                            },
                            Some(reason),
                        );
                    }
                }
                match serde_json::from_str::<MonitorSettings>(&text) {
                    Ok(mut settings) => {
                        settings.migrate_style();
                        let settings = normalize(settings);
                        (
                            Self {
                                path,
                                current: settings,
                                read_only_reason: None,
                            },
                            None,
                        )
                    }
                    Err(error) => (
                        Self {
                            path,
                            current: MonitorSettings::default(),
                            read_only_reason: None,
                        },
                        Some(format!("验证版配置无法解析，原文件未覆盖：{error}")),
                    ),
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => (
                Self {
                    path,
                    current: MonitorSettings::default(),
                    read_only_reason: None,
                },
                None,
            ),
            Err(error) => (
                Self {
                    path,
                    current: MonitorSettings::default(),
                    read_only_reason: None,
                },
                Some(format!("验证版配置读取失败：{error}")),
            ),
        }
    }

    /// Reject protected files first; persist before publishing new settings to the renderer.
    pub fn commit(&mut self, candidate: MonitorSettings) -> Result<(), String> {
        if let Some(reason) = &self.read_only_reason {
            return Err(reason.clone());
        }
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
    settings.font_size = settings.font_size.clamp(10, crate::osd_model::MAX_FONT_SIZE);
    settings.item_gap = settings.item_gap.min(20);
    settings.opacity = settings.opacity.clamp(20, 100);
    if !REFRESH_INTERVALS.contains(&settings.refresh_interval) {
        settings.refresh_interval = 1000;
    }
    settings.item_rows.retain(|_, row| (1..=5).contains(row));
    // 游戏白名单：清空空项、统一 exe 小写、按归一化路径/exe 去重并限制规模。
    let mut seen_games = HashSet::new();
    let mut whitelist = Vec::new();
    for mut entry in std::mem::take(&mut settings.game_whitelist) {
        entry.exe = entry.exe.trim().to_lowercase();
        entry.path = entry.path.trim().to_string();
        entry.name = entry.name.trim().to_string();
        entry.source = entry.source.trim().to_lowercase();
        if entry.exe.is_empty() && !entry.path.is_empty() {
            entry.exe = std::path::Path::new(&entry.path)
                .file_name()
                .map(|name| name.to_string_lossy().to_lowercase())
                .unwrap_or_default();
        }
        if entry.name.is_empty() {
            entry.name = normalize_exe_stem(&entry.exe);
        }
        if entry.source.is_empty() {
            entry.source = "manual".into();
        }
        if entry.exe.is_empty() && entry.path.is_empty() {
            continue;
        }
        let key = if entry.path.is_empty() {
            format!("exe:{}", normalize_exe_stem(&entry.exe))
        } else {
            format!("path:{}", normalize_game_path(&entry.path))
        };
        if seen_games.insert(key) {
            whitelist.push(entry);
            if whitelist.len() >= 256 {
                break;
            }
        }
    }
    settings.game_whitelist = whitelist;
    let mut seen_excluded = HashSet::new();
    settings.excluded_game_paths = settings
        .excluded_game_paths
        .into_iter()
        .map(|path| normalize_game_path(&path))
        .filter(|path| !path.is_empty() && seen_excluded.insert(path.clone()))
        .take(512)
        .collect();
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

/// 把 OSD 显示范围枚举转成界面按钮索引。
///
/// 返回：0 仅游戏、1 游戏与桌面、2 全部窗口。
/// 注意：索引顺序必须与 `MonitorData.scope` 及 Slint 按钮数组一致。
pub fn scope_index(scope: OsdScope) -> i32 {
    match scope {
        OsdScope::GameOnly => 0,
        OsdScope::GameAndDesktop => 1,
        OsdScope::Always => 2,
    }
}

/// 把界面按钮索引还原成 OSD 显示范围枚举。
///
/// 参数：`index` 为界面传来的选项索引。
/// 返回：仅接受 0/1/2；越界或非法值退回默认的 `Always`，绝不 panic。
pub fn scope_from_index(index: i32) -> OsdScope {
    match index {
        0 => OsdScope::GameOnly,
        1 => OsdScope::GameAndDesktop,
        _ => OsdScope::Always,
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
        assert_eq!(
            (
                store.current.enabled,
                store.current.opacity,
                store.current.font_size,
                store.current.item_gap,
            ),
            (true, 70, 13, 5)
        );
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
    /// 新版本配置即使包含未知字段，也只能只读打开；提交不得改动内存或原始字节。
    #[test]
    fn future_settings_reject_commit_without_changing_current_or_bytes() {
        let fixture = Fixture::new();
        let path = fixture.0.join("settings.json");
        let mut settings = MonitorSettings {
            style_version: STYLE_VERSION + 1,
            opacity: 80,
            font_size: 18,
            item_gap: 3,
            item_order: vec!["gpu_temp".into(), "cpu".into()],
            ..Default::default()
        };
        settings.item_rows.insert("cpu".into(), 3);
        settings.display_items.fps = true;
        let mut value = serde_json::to_value(&settings).unwrap();
        value["future_option"] = serde_json::json!({"must_keep": [1, 2, 3]});
        let original = format!(" \r\n{}\r\n", serde_json::to_string_pretty(&value).unwrap());
        fs::write(&path, original.as_bytes()).unwrap();

        let (mut store, warning) = SettingsStore::open(&fixture.0);
        assert_eq!(store.path, path);
        let warning = warning.unwrap();
        assert!(warning.contains("只读保护"));
        assert!(warning.contains(&(STYLE_VERSION + 1).to_string()));
        let current = serde_json::to_value(&store.current).unwrap();
        assert_eq!(current, serde_json::to_value(&settings).unwrap());
        assert_eq!(fs::read(&path).unwrap(), original.as_bytes());
        for _ in 0..2 {
            let mut candidate = store.current.clone();
            candidate.enabled = !candidate.enabled;
            // Changing the candidate version cannot clear the store's protection.
            candidate.style_version = STYLE_VERSION;
            assert_eq!(store.commit(candidate).unwrap_err(), warning);
            assert_eq!(serde_json::to_value(&store.current).unwrap(), current);
            assert_eq!(fs::read(&path).unwrap(), original.as_bytes());
            assert_eq!(fs::read_dir(&fixture.0).unwrap().count(), 1);
        }
        let (mut reopened, warning) = SettingsStore::open(&fixture.0);
        assert!(warning.unwrap().contains("只读保护"));
        assert!(reopened.commit(MonitorSettings::default()).is_err());
        assert_eq!(fs::read(&path).unwrap(), original.as_bytes());
    }
    /// 未来字段类型改变或版本超过 u32 时，也不能退回可写的默认配置。
    #[test]
    fn incompatible_future_schema_still_protects_original_bytes() {
        for version in [u64::from(STYLE_VERSION) + 1, u64::from(u32::MAX) + 1] {
            let fixture = Fixture::new();
            let path = fixture.0.join("settings.json");
            let original = format!(
                "{{\"style_version\":{version},\"position\":\"FuturePosition\",\"enabled\":{{\"new\":true}}}}\n"
            );
            fs::write(&path, original.as_bytes()).unwrap();
            let (mut store, warning) = SettingsStore::open(&fixture.0);
            assert!(warning.unwrap().contains("只读保护"));
            let current = serde_json::to_value(&store.current).unwrap();
            let mut candidate = store.current.clone();
            candidate.enabled = !candidate.enabled;
            assert!(store.commit(candidate).unwrap_err().contains("只读保护"));
            assert_eq!(serde_json::to_value(&store.current).unwrap(), current);
            assert_eq!(fs::read(&path).unwrap(), original.as_bytes());
            assert_eq!(fs::read_dir(&fixture.0).unwrap().count(), 1);
        }
    }
    /// 旧配置仍只在载入内存时迁移，提交可写；当前版本必须保留用户样式。
    #[test]
    fn legacy_migration_and_current_version_remain_writable() {
        for version in [None, Some(STYLE_VERSION - 1), Some(STYLE_VERSION)] {
            let fixture = Fixture::new();
            let path = fixture.0.join("settings.json");
            let mut settings = MonitorSettings {
                opacity: 80,
                font_size: 18,
                item_gap: 3,
                item_order: vec!["gpu_temp".into(), "cpu".into()],
                position: MonitorPosition::BottomRight,
                refresh_interval: 500,
                ..Default::default()
            };
            settings.item_rows.insert("cpu".into(), 3);
            settings.display_items.fps = true;
            let mut value = serde_json::to_value(&settings).unwrap();
            if let Some(version) = version {
                value["style_version"] = serde_json::json!(version);
            } else {
                value.as_object_mut().unwrap().remove("style_version");
            }
            let original = serde_json::to_vec_pretty(&value).unwrap();
            fs::write(&path, &original).unwrap();
            let (mut store, warning) = SettingsStore::open(&fixture.0);
            assert!(warning.is_none());
            assert_eq!(fs::read(&path).unwrap(), original);
            if version != Some(STYLE_VERSION) {
                settings.opacity = 70;
                settings.font_size = 13;
                settings.item_gap = 5;
                settings.item_order.clear();
            }
            assert_eq!(
                serde_json::to_value(&store.current).unwrap(),
                serde_json::to_value(&settings).unwrap()
            );
            store.commit(store.current.clone()).unwrap();
            let (reopened, warning) = SettingsStore::open(&fixture.0);
            assert!(warning.is_none());
            assert_eq!(
                serde_json::to_value(&reopened.current).unwrap(),
                serde_json::to_value(&settings).unwrap()
            );
        }
    }
    /// 保存失败时不得把候选设置发布成当前生效值。
    #[test]
    fn failed_commit_does_not_publish_candidate() {
        let fixture = Fixture::new();
        let bad_parent = fixture.0.join("not-a-directory");
        fs::write(&bad_parent, "sentinel").unwrap();
        let (mut store, _) = SettingsStore::open(&bad_parent);
        let mut candidate = store.current.clone();
        let original_enabled = store.current.enabled;
        candidate.enabled = !original_enabled;
        assert!(store.commit(candidate).is_err());
        assert_eq!(store.current.enabled, original_enabled);
        assert_eq!(fs::read_to_string(bad_parent).unwrap(), "sentinel");
    }
    /// 归一化只收敛越界数值，不得重置用户已选的项目与顺序。
    #[test]
    fn native_controls_normalize_ranges_without_resetting_choices() {
        let mut candidate = MonitorSettings {
            font_size: 250,
            item_gap: 255,
            opacity: 0,
            refresh_interval: 3,
            ..Default::default()
        };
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

    /// 三个显示范围按钮与枚举一一对应，越界值退回默认的全部窗口。
    #[test]
    fn display_scopes_round_trip_and_default_to_always() {
        for scope in [OsdScope::GameOnly, OsdScope::GameAndDesktop, OsdScope::Always] {
            assert_eq!(scope_from_index(scope_index(scope)), scope);
        }
        assert_eq!(scope_index(OsdScope::GameOnly), 0);
        assert_eq!(scope_index(OsdScope::GameAndDesktop), 1);
        assert_eq!(scope_index(OsdScope::Always), 2);
        assert_eq!(scope_from_index(-1), OsdScope::Always);
        assert_eq!(scope_from_index(99), OsdScope::Always);
    }

    /// 白名单归一化：清空空白、补全 exe/名称/来源、按归一化路径去重、忽略路径去重。
    #[test]
    fn game_whitelist_normalization_is_deduped_and_safe() {
        let candidate = MonitorSettings {
            game_whitelist: vec![
                crate::hardware::types::GameWhitelistEntry {
                    exe: "  ".into(),
                    path: r"D:\Games\SomeGame\SomeGame.exe".into(),
                    name: String::new(),
                    source: String::new(),
                },
                crate::hardware::types::GameWhitelistEntry {
                    exe: "SomeGame.EXE".into(),
                    path: r"d:/games/somegame/somegame.exe".into(),
                    name: "Some Game".into(),
                    source: "Steam".into(),
                },
                crate::hardware::types::GameWhitelistEntry {
                    exe: " ".into(),
                    path: " ".into(),
                    name: " ".into(),
                    source: "manual".into(),
                },
                crate::hardware::types::GameWhitelistEntry {
                    exe: "Legacy.EXE".into(),
                    path: String::new(),
                    name: String::new(),
                    source: String::new(),
                },
            ],
            excluded_game_paths: vec![
                r"D:\Ignored\One.exe".into(),
                r"d:/ignored/one.exe".into(),
                "   ".into(),
            ],
            auto_discover_games: false,
            ..Default::default()
        };
        let value = normalize(candidate);
        assert_eq!(value.game_whitelist.len(), 2);
        assert_eq!(value.game_whitelist[0].exe, "somegame.exe");
        assert_eq!(value.game_whitelist[0].name, "somegame");
        assert_eq!(value.game_whitelist[0].source, "manual");
        assert_eq!(value.game_whitelist[1].exe, "legacy.exe");
        assert_eq!(value.game_whitelist[1].name, "legacy");
        assert_eq!(value.excluded_game_paths, [r"d:\ignored\one.exe"]);
        assert!(!value.auto_discover_games);
    }
}
