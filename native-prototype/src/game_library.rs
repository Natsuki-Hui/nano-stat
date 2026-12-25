//! 本机游戏库发现：只生成“未启用候选”，绝不直接加入游戏白名单。
//!
//! 扫描 Steam `libraryfolders.vdf`/`appmanifest_*.acf`、Epic 清单、常见
//! GOG/Xbox/WeGame/HoYoPlay 目录，以及固定盘根目录下的已知独立游戏安装目录。
//! 结果仅用于设置页展示与一键确认；内置名单之外的候选默认不贴靠，
//! 避免把 Steam 库中的 Blender、Wallpaper Engine、3DMark 等软件误当游戏。

use crate::hardware::types::{normalize_game_path, GameWhitelistEntry};
use std::{collections::HashSet, fs, path::{Path, PathBuf}};

const MAX_DISCOVERED: usize = 200;
const MAX_DEPTH: usize = 4;
const MAX_VISITED_FILES: usize = 4000;

/// 扫描本机已安装游戏库，返回去重后的候选 exe 列表（全部未启用）。
pub fn discover() -> Vec<GameWhitelistEntry> {
    let mut entries = Vec::new();
    entries.extend(discover_steam());
    entries.extend(discover_epic());
    discover_known_installs(&mut entries);
    discover_common_roots(&mut entries);
    dedupe_and_limit(entries)
}

/// 读取 Steam 注册表安装目录（HKCU SteamPath 优先，其次 HKLM InstallPath）。
fn read_registry_string(
    hkey: windows::Win32::System::Registry::HKEY,
    subkey: windows::core::PCWSTR,
    value: windows::core::PCWSTR,
) -> Option<String> {
    use windows::Win32::System::Registry::{RegGetValueW, RRF_RT_REG_SZ};
    let mut buf = [0u16; 1024];
    let mut bytes = (buf.len() * std::mem::size_of::<u16>()) as u32;
    let status = unsafe {
        RegGetValueW(
            hkey,
            subkey,
            value,
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
    };
    if status.0 != 0 || bytes < 2 {
        return None;
    }
    let len = (bytes as usize / std::mem::size_of::<u16>()).min(buf.len());
    let text = String::from_utf16_lossy(&buf[..len]);
    let text = text.trim_end_matches('\0').trim();
    (!text.is_empty()).then(|| text.to_string())
}

fn steam_roots() -> Vec<PathBuf> {
    use windows::core::w;
    use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
    let mut roots = Vec::new();
    if let Some(path) = read_registry_string(
        windows::Win32::System::Registry::HKEY_CURRENT_USER,
        w!("Software\\Valve\\Steam"),
        w!("SteamPath"),
    ) {
        roots.push(PathBuf::from(path));
    }
    if let Some(path) = read_registry_string(
        HKEY_LOCAL_MACHINE,
        w!("SOFTWARE\\WOW6432Node\\Valve\\Steam"),
        w!("InstallPath"),
    ) {
        roots.push(PathBuf::from(path));
    }
    if let Some(program_files) = std::env::var_os("ProgramFiles(x86)") {
        let default = PathBuf::from(program_files).join("Steam");
        if default.is_dir() {
            roots.push(default);
        }
    }
    dedupe_paths(roots)
}

fn dedupe_paths(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    paths
        .into_iter()
        .filter(|path| seen.insert(normalize_game_path(&path.to_string_lossy())))
        .collect()
}

fn discover_steam() -> Vec<GameWhitelistEntry> {
    let roots = steam_roots();
    let mut libraries = roots.clone();
    for root in &roots {
        let vdf = root.join("steamapps").join("libraryfolders.vdf");
        if let Ok(text) = fs::read_to_string(&vdf) {
            libraries.extend(parse_vdf_paths(&text));
        }
    }
    let mut entries = Vec::new();
    for library in dedupe_paths(libraries) {
        let steamapps = library.join("steamapps");
        let Ok(read_dir) = fs::read_dir(&steamapps) else {
            continue;
        };
        for item in read_dir.flatten() {
            let file_name = item.file_name();
            let file_name = file_name.to_string_lossy();
            if !file_name.starts_with("appmanifest_") || !file_name.ends_with(".acf") {
                continue;
            }
            let Ok(text) = fs::read_to_string(item.path()) else {
                continue;
            };
            let Some(name) = parse_acf_value(&text, "name") else {
                continue;
            };
            let Some(installdir) = parse_acf_value(&text, "installdir") else {
                continue;
            };
            if name.to_ascii_lowercase().contains("redistributable")
                || installdir.eq_ignore_ascii_case("Steamworks Shared")
            {
                continue;
            }
            let root = steamapps.join("common").join(&installdir);
            add_app_dir(&mut entries, &root, &name, "steam", &installdir);
        }
    }
    entries
}

fn discover_epic() -> Vec<GameWhitelistEntry> {
    let mut manifests = Vec::new();
    if let Some(program_data) = std::env::var_os("ProgramData") {
        let base = PathBuf::from(program_data);
        manifests.push(base.join("Epic").join("EpicGamesLauncher").join("Data").join("Manifests"));
        manifests.push(base.join("EpicGamesLauncher").join("Data").join("Manifests"));
    }
    let mut entries = Vec::new();
    for dir in dedupe_paths(manifests) {
        let Ok(read_dir) = fs::read_dir(&dir) else {
            continue;
        };
        for item in read_dir.flatten() {
            if !item.path().extension().is_some_and(|ext| ext.eq_ignore_ascii_case("item")) {
                continue;
            }
            let Ok(text) = fs::read_to_string(item.path()) else {
                continue;
            };
            let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
                continue;
            };
            let display = value
                .get("DisplayName")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string();
            let Some(install_location) = value.get("InstallLocation").and_then(|v| v.as_str()) else {
                continue;
            };
            let install_dir = PathBuf::from(install_location);
            if !install_dir.is_dir() {
                continue;
            }
            if let Some(launch) = value.get("LaunchExecutable").and_then(|v| v.as_str()) {
                let path = install_dir.join(launch);
                if is_usable_exe(&path) && !is_known_non_game_library_app(&display, &install_dir, &display) {
                    entries.push(entry_for(&path, &display, "epic"));
                    continue;
                }
            }
            add_app_dir(&mut entries, &install_dir, &display, "epic", &display);
        }
    }
    entries
}

/// 已知独立安装布局：覆盖不挂在 Steam/Epic 等平台游戏库里的游戏目录。
struct KnownInstall {
    folders: &'static [&'static str],
    rel_exes: &'static [&'static str],
    search_roots: &'static [&'static str],
    preferred_exes: &'static [&'static str],
    display_name: &'static str,
    source: &'static str,
    hint: &'static str,
}

const KNOWN_INSTALLS: &[KnownInstall] = &[
    KnownInstall {
        folders: &["Genshin Impact Game"],
        rel_exes: &["YuanShen.exe", "GenshinImpact.exe"],
        search_roots: &[],
        preferred_exes: &[],
        display_name: "原神",
        source: "mihoyo",
        hint: "YuanShen",
    },
    KnownInstall {
        folders: &["Star Rail Game"],
        rel_exes: &["StarRail.exe"],
        search_roots: &[],
        preferred_exes: &[],
        display_name: "崩坏：星穹铁道",
        source: "mihoyo",
        hint: "StarRail",
    },
    KnownInstall {
        folders: &["ZenlessZoneZero Game"],
        rel_exes: &["ZenlessZoneZero.exe"],
        search_roots: &[],
        preferred_exes: &[],
        display_name: "绝区零",
        source: "mihoyo",
        hint: "ZenlessZoneZero",
    },
    KnownInstall {
        folders: &["Neverness To Everness"],
        rel_exes: &[
            "Client/WindowsNoEditor/HT/Binaries/Win64/HTGame.exe",
            "HTGame.exe",
        ],
        search_roots: &[],
        preferred_exes: &[],
        display_name: "Neverness To Everness",
        source: "local",
        hint: "HTGame",
    },
    KnownInstall {
        folders: &["ForzaHorizon6", "Forza Horizon 6"],
        rel_exes: &["forzahorizon6.exe"],
        search_roots: &[],
        preferred_exes: &[],
        display_name: "Forza Horizon 6",
        source: "local",
        hint: "ForzaHorizon6",
    },
    KnownInstall {
        folders: &["GTA6", "GTA VI"],
        rel_exes: &[],
        search_roots: &["GAME"],
        preferred_exes: &["game_scarlett_master"],
        display_name: "GTA6",
        source: "local",
        hint: "GTA6",
    },
    KnownInstall {
        folders: &["LONGSHOT"],
        rel_exes: &[],
        search_roots: &["LongshotLauncher-data/versions"],
        preferred_exes: &["longshot"],
        display_name: "Longshot",
        source: "local",
        hint: "LONGSHOT",
    },
];

/// 枚举固定磁盘根目录（跳过光驱、网络盘和未挂载盘符）。
fn fixed_drive_roots() -> Vec<PathBuf> {
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::GetDriveTypeW;
    const DRIVE_FIXED_TYPE: u32 = 3;
    (b'A'..=b'Z')
        .filter_map(|letter| {
            let root = format!("{}:\\", letter as char);
            let wide: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();
            let kind = unsafe { GetDriveTypeW(PCWSTR(wide.as_ptr())) };
            (kind == DRIVE_FIXED_TYPE && Path::new(&root).is_dir()).then(|| PathBuf::from(root))
        })
        .collect()
}

fn discover_known_installs(entries: &mut Vec<GameWhitelistEntry>) {
    let drives = fixed_drive_roots();
    discover_known_installs_in(&drives, entries);
}

/// 只读取每个固定盘根目录，匹配已知游戏目录名；不会递归遍历整块磁盘。
fn discover_known_installs_in(drives: &[PathBuf], entries: &mut Vec<GameWhitelistEntry>) {
    for drive in drives {
        let Ok(read_dir) = fs::read_dir(drive) else {
            continue;
        };
        for item in read_dir.flatten() {
            let dir = item.path();
            if !dir.is_dir() {
                continue;
            }
            let folder = item.file_name().to_string_lossy().to_string();
            let Some(spec) = KNOWN_INSTALLS.iter().find(|spec| {
                spec.folders
                    .iter()
                    .any(|known| folder.trim().eq_ignore_ascii_case(known))
            }) else {
                continue;
            };
            add_known_install(entries, &dir, spec);
        }
    }
}

fn add_known_install(entries: &mut Vec<GameWhitelistEntry>, root: &Path, spec: &KnownInstall) {
    if is_known_non_game_library_app(spec.display_name, root, spec.hint) {
        return;
    }
    for rel in spec.rel_exes {
        let path = root.join(rel);
        if is_usable_exe(&path) {
            entries.push(entry_for(&path, spec.display_name, spec.source));
            return;
        }
    }
    let search_roots: Vec<PathBuf> = if spec.search_roots.is_empty() {
        vec![root.to_path_buf()]
    } else {
        spec.search_roots
            .iter()
            .map(|rel| root.join(rel))
            .filter(|path| path.is_dir())
            .collect()
    };
    let mut candidates = Vec::new();
    for search_root in &search_roots {
        candidates.extend(collect_exes(search_root, spec.hint));
    }
    // 目录结构变化导致预期子目录缺失时，最多再做一次有上限的根目录扫描。
    if candidates.is_empty() && !spec.search_roots.is_empty() {
        candidates.extend(collect_exes(root, spec.hint));
    }
    let preferred: HashSet<String> = spec
        .preferred_exes
        .iter()
        .map(|name| name.to_ascii_lowercase())
        .collect();
    let picked = if preferred.is_empty() {
        candidates.into_iter().max_by_key(|candidate| candidate.score)
    } else {
        candidates
            .into_iter()
            .filter(|candidate| {
                candidate
                    .path
                    .file_stem()
                    .is_some_and(|stem| preferred.contains(&stem.to_string_lossy().to_ascii_lowercase()))
            })
            .max_by_key(|candidate| candidate.score)
    };
    if let Some(candidate) = picked {
        entries.push(entry_for(&candidate.path, spec.display_name, spec.source));
    }
}

/// 扫描常见平台目录；只检查固定的浅层位置，不做全盘搜索。
fn discover_common_roots(entries: &mut Vec<GameWhitelistEntry>) {
    let mut bases = Vec::new();
    if let Some(program_files) = std::env::var_os("ProgramFiles") {
        bases.push(PathBuf::from(program_files));
    }
    if let Some(program_files) = std::env::var_os("ProgramFiles(x86)") {
        bases.push(PathBuf::from(program_files));
    }
    let drives = fixed_drive_roots();
    let mut hoyo_roots = Vec::new();
    for base in &bases {
        hoyo_roots.push(base.join("HoYoPlay").join("games"));
        hoyo_roots.push(base.join("miHoYo Launcher").join("games"));
    }
    for drive in &drives {
        hoyo_roots.push(drive.join("HoYoPlay").join("games"));
        hoyo_roots.push(drive.join("miHoYo Launcher").join("games"));
    }
    for root in dedupe_paths(hoyo_roots) {
        add_immediate_subdirs(entries, &root, "hoyoplay");
    }
    let mut wegame_roots = Vec::new();
    for base in &bases {
        wegame_roots.push(base.join("WeGame").join("rail_apps"));
        wegame_roots.push(base.join("WeGameApps"));
    }
    for drive in &drives {
        wegame_roots.push(drive.join("WeGameApps"));
    }
    for root in dedupe_paths(wegame_roots) {
        add_immediate_subdirs(entries, &root, "wegame");
    }
    let mut xbox_roots = Vec::new();
    let mut gog_roots = Vec::new();
    for drive in &drives {
        xbox_roots.push(drive.join("XboxGames"));
        gog_roots.push(drive.join("GOG Games"));
    }
    for root in dedupe_paths(xbox_roots) {
        add_immediate_subdirs(entries, &root, "xbox");
    }
    for root in dedupe_paths(gog_roots) {
        add_immediate_subdirs(entries, &root, "gog");
    }
}

fn add_immediate_subdirs(entries: &mut Vec<GameWhitelistEntry>, root: &Path, source: &str) {
    let Ok(read_dir) = fs::read_dir(root) else {
        return;
    };
    for item in read_dir.flatten() {
        let dir = item.path();
        if !dir.is_dir() || is_skipped_dir(&dir) {
            continue;
        }
        let name = item.file_name().to_string_lossy().to_string();
        // Xbox 安装目录常见 `<Game>\Content`，其余平台直接扫描游戏根目录。
        let content = dir.join("Content");
        let scan_root = if source == "xbox" && content.is_dir() {
            content
        } else {
            dir
        };
        add_app_dir(entries, &scan_root, &name, source, &name);
    }
}

fn add_app_dir(
    entries: &mut Vec<GameWhitelistEntry>,
    root: &Path,
    display_name: &str,
    source: &str,
    hint: &str,
) {
    if !root.is_dir() || is_known_non_game_library_app(display_name, root, hint) {
        return;
    }
    let hint = if hint.trim().is_empty() { display_name } else { hint };
    let mut candidates = collect_exes(root, hint);
    candidates.sort_by_key(|candidate| std::cmp::Reverse(candidate.score));
    let mut added = 0usize;
    let mut seen_names = HashSet::new();
    for candidate in candidates {
        let exe = candidate
            .path
            .file_name()
            .map(|name| name.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if exe.is_empty() || !seen_names.insert(exe) {
            continue;
        }
        let mut entry = entry_for(&candidate.path, display_name, source);
        if entry.exe.is_empty() {
            continue;
        }
        entry.name = display_name.trim().to_string();
        entries.push(entry);
        added += 1;
        if added >= 2 {
            break;
        }
    }
}

struct ExeCandidate {
    path: PathBuf,
    score: i64,
}

fn entry_for(path: &Path, display_name: &str, source: &str) -> GameWhitelistEntry {
    let exe = path
        .file_name()
        .map(|name| name.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let fallback = Path::new(&exe)
        .file_stem()
        .map(|stem| stem.to_string_lossy().to_string())
        .unwrap_or_else(|| exe.clone());
    GameWhitelistEntry {
        exe,
        path: path.to_string_lossy().replace('/', "\\"),
        name: if display_name.trim().is_empty() {
            fallback
        } else {
            display_name.trim().to_string()
        },
        source: source.to_string(),
    }
}

fn collect_exes(root: &Path, display_hint: &str) -> Vec<ExeCandidate> {
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    let mut visited = 0usize;
    let mut candidates = Vec::new();
    let hint_tokens = alnum_lower(display_hint);
    while let Some((dir, depth)) = stack.pop() {
        if depth > MAX_DEPTH || visited >= MAX_VISITED_FILES {
            continue;
        }
        let Ok(read_dir) = fs::read_dir(&dir) else {
            continue;
        };
        for item in read_dir.flatten() {
            visited += 1;
            if visited > MAX_VISITED_FILES {
                break;
            }
            let path = item.path();
            let Some(name) = path.file_name().map(|n| n.to_string_lossy().to_string()) else {
                continue;
            };
            if name.starts_with('.') {
                continue;
            }
            if path.is_dir() {
                if !is_skipped_dir(&path) {
                    stack.push((path, depth + 1));
                }
                continue;
            }
            if !path.is_file() || !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) {
                continue;
            }
            let Some(stem) = path.file_stem().map(|s| s.to_string_lossy().to_string()) else {
                continue;
            };
            if is_skipped_exe(&stem) {
                continue;
            }
            let size = item.metadata().map(|m| m.len()).unwrap_or(0);
            candidates.push(ExeCandidate {
                path,
                score: rank_candidate(&stem, &hint_tokens, depth, size),
            });
        }
    }
    candidates
}

/// 仅过滤 Steam/Epic 游戏库里常见的创作、跑分、监控工具，减少候选噪声。
/// 不参与 OSD 贴靠判定：未知程序仍然一律按普通应用处理。
fn is_known_non_game_library_app(display_name: &str, root: &Path, hint: &str) -> bool {
    let root_name = root
        .file_name()
        .map(|name| name.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let mut haystack = format!("{display_name} {hint} {root_name}").to_ascii_lowercase();
    haystack.insert(0, ' ');
    haystack.push(' ');
    [
        " blender ",
        " 3dmark ",
        " 3dmarktimespy",
        " 3dmark_time_spy",
        " wallpaper engine ",
        " wallpaper_engine ",
        " wallpaperengine ",
        " vrmark ",
        " cinebench ",
        " geekbench ",
        " furmark ",
        " superposition benchmark ",
        " unigine ",
        " aida64 ",
        " cpu-z ",
        " cpuz ",
        " gpu-z ",
        " gpuz ",
        " hwinfo ",
        " hwmonitor ",
        " crystaldisk",
        " rivatuner ",
        " msi afterburner ",
        " obs studio ",
        " streamlabs ",
        " davinci resolve ",
        " adobe ",
        " photoshop ",
        " premiere ",
        " after effects ",
        " krita ",
        " gimp ",
        " unity hub ",
        " unreal engine ",
        " visual studio ",
        " android studio ",
    ]
    .iter()
    .any(|marker| haystack.contains(marker))
}

fn is_usable_exe(path: &Path) -> bool {
    path.is_file()
        && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"))
        && path
            .file_stem()
            .is_some_and(|stem| !is_skipped_exe(&stem.to_string_lossy()))
}

fn is_skipped_dir(path: &Path) -> bool {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    [
        "redist",
        "_commonredist",
        "support",
        "crashreport",
        "easyanticheat",
        "battleye",
        "directx",
        "dotnet",
        "vcredist",
        "steamworks shared",
        "installscript",
        "node_modules",
        "__pycache__",
    ]
    .iter()
    .any(|needle| name.contains(needle))
}

fn is_skipped_exe(stem: &str) -> bool {
    let lower = stem.to_ascii_lowercase();
    [
        "unins",
        "setup",
        "install",
        "crash",
        "report",
        "helper",
        "service",
        "updater",
        "update",
        "launcher",
        "bootstrap",
        "redist",
        "dxsetup",
        "vcredist",
        "easyanticheat",
        "battleye",
        "config",
        "diagnostic",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

fn alnum_lower(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

fn rank_candidate(stem: &str, hint: &str, depth: usize, size: u64) -> i64 {
    let stem = alnum_lower(stem);
    let mut score = (MAX_DEPTH.saturating_sub(depth) as i64) * 300;
    if !stem.is_empty() && !hint.is_empty() && (hint.contains(&stem) || stem.contains(hint)) {
        score += 1000;
    }
    score += (size.max(1) as f64).log10() as i64 * 20;
    score
}

fn parse_vdf_paths(text: &str) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for line in text.lines() {
        let tokens = quoted_tokens(line);
        if tokens.len() >= 2 && tokens[0].eq_ignore_ascii_case("path") {
            let value = unescape_vdf(tokens[1]).trim().to_string();
            if !value.is_empty() {
                paths.push(PathBuf::from(value));
            }
        }
    }
    paths
}

fn parse_acf_value(text: &str, key: &str) -> Option<String> {
    for line in text.lines() {
        let tokens = quoted_tokens(line);
        if tokens.len() >= 2 && tokens[0].eq_ignore_ascii_case(key) {
            return Some(unescape_vdf(tokens[1]));
        }
    }
    None
}

fn quoted_tokens(line: &str) -> Vec<&str> {
    line.split('"').skip(1).step_by(2).collect()
}

fn unescape_vdf(value: &str) -> String {
    value.replace("\\\\", "\\")
}

fn dedupe_and_limit(entries: Vec<GameWhitelistEntry>) -> Vec<GameWhitelistEntry> {
    let mut seen = HashSet::new();
    let mut result = Vec::new();
    for mut entry in entries {
        entry.exe = entry.exe.trim().to_lowercase();
        entry.path = entry.path.trim().to_string();
        entry.name = entry.name.trim().to_string();
        entry.source = entry.source.trim().to_lowercase();
        if entry.exe.is_empty() || entry.path.is_empty() {
            continue;
        }
        let key = normalize_game_path(&entry.path);
        if seen.insert(key) {
            result.push(entry);
            if result.len() >= MAX_DISCOVERED {
                break;
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    struct TempDir(PathBuf);
    impl TempDir {
        fn new(tag: &str) -> Self {
            static SEQ: AtomicU64 = AtomicU64::new(0);
            let path = std::env::temp_dir().join(format!(
                "nanostat-game-library-{}-{}-{}-{}",
                tag,
                std::process::id(),
                SEQ.fetch_add(1, Ordering::Relaxed),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            if self.0.file_name().is_some_and(|n| n.to_string_lossy().starts_with("nanostat-game-library-")) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
    }

    #[test]
    fn vdf_paths_and_acf_values_parse() {
        let vdf = r#"
"libraryfolders"
{
    "0"
    {
        "path" "C:\\Program Files (x86)\\Steam"
    }
    "1"
    {
        "path" "D:\\SteamLibrary"
    }
}
"#;
        assert_eq!(
            parse_vdf_paths(vdf),
            vec![
                PathBuf::from(r"C:\Program Files (x86)\Steam"),
                PathBuf::from(r"D:\SteamLibrary")
            ]
        );
        let acf = "\"AppState\"\n{\n\t\"name\"\t\t\"Some Game\"\n\t\"installdir\"\t\t\"Some Game\"\n}\n";
        assert_eq!(parse_acf_value(acf, "name").as_deref(), Some("Some Game"));
        assert_eq!(parse_acf_value(acf, "installdir").as_deref(), Some("Some Game"));
        assert_eq!(parse_acf_value(acf, "missing"), None);
    }

    #[test]
    fn discovery_skips_helpers_and_ranks_game_exe() {
        let temp = TempDir::new("rank");
        let root = temp.0.join("Some Game");
        let bin = root.join("Binaries").join("Win64");
        fs::create_dir_all(&bin).unwrap();
        fs::create_dir_all(root.join("EasyAntiCheat")).unwrap();
        fs::write(root.join("SomeGame.exe"), vec![0u8; 4096]).unwrap();
        fs::write(root.join("SomeGame-Updater.exe"), vec![0u8; 128]).unwrap();
        fs::write(root.join("crash_reporter.exe"), vec![0u8; 128]).unwrap();
        fs::write(bin.join("SomeGame-Win64-Shipping.exe"), vec![0u8; 8192]).unwrap();
        fs::write(root.join("EasyAntiCheat").join("EasyAntiCheat.exe"), vec![0u8; 64]).unwrap();

        let mut entries = Vec::new();
        add_app_dir(&mut entries, &root, "Some Game", "steam", "Some Game");
        assert_eq!(entries.len(), 2);
        assert!(entries.iter().all(|entry| entry.source == "steam"));
        assert!(entries.iter().any(|entry| entry.exe == "somegame.exe"));
        assert!(entries.iter().any(|entry| entry.exe == "somegame-win64-shipping.exe"));
        assert!(entries.iter().all(|entry| {
            !entry.exe.contains("updater") && !entry.exe.contains("crash") && !entry.exe.contains("easyanticheat")
        }));
    }

    #[test]
    fn discovery_skips_known_non_game_tools() {
        assert!(is_known_non_game_library_app("Blender", Path::new(r"D:\SteamLibrary\steamapps\common\Blender"), "Blender"));
        assert!(is_known_non_game_library_app("3DMark", Path::new(r"D:\SteamLibrary\steamapps\common\3DMark"), "3DMark"));
        assert!(is_known_non_game_library_app(
            "Wallpaper Engine",
            Path::new(r"D:\SteamLibrary\steamapps\common\wallpaper_engine"),
            "wallpaper_engine"
        ));
        assert!(!is_known_non_game_library_app("Elden Ring", Path::new(r"D:\SteamLibrary\steamapps\common\ELDEN RING"), "ELDEN RING"));
        assert!(!is_known_non_game_library_app("绝区零", Path::new(r"D:\Games\ZenlessZoneZero Game"), "ZenlessZoneZero Game"));

        let temp = TempDir::new("skip-tools");
        let root = temp.0.join("Blender");
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("blender.exe"), vec![0u8; 4096]).unwrap();
        let mut entries = Vec::new();
        add_app_dir(&mut entries, &root, "Blender", "steam", "Blender");
        assert!(entries.is_empty());
    }

    #[test]
    fn epics_and_duplicates_are_deduped_by_path() {
        let entries = vec![
            GameWhitelistEntry {
                exe: "Game.EXE".into(),
                path: r"D:/Games/Game.exe".into(),
                name: "Game".into(),
                source: "Steam".into(),
            },
            GameWhitelistEntry {
                exe: "game.exe".into(),
                path: r"d:\games\game.exe".into(),
                name: "Game".into(),
                source: "epic".into(),
            },
            GameWhitelistEntry {
                exe: "".into(),
                path: r"d:\games\bad.exe".into(),
                name: "Bad".into(),
                source: "steam".into(),
            },
        ];
        let deduped = dedupe_and_limit(entries);
        assert_eq!(deduped.len(), 1);
        assert_eq!(deduped[0].exe, "game.exe");
        assert_eq!(deduped[0].source, "steam");
    }

    #[test]
    fn known_installs_find_standalone_games_per_drive() {
        let temp = TempDir::new("known-installs");
        let drive_d = temp.0.join("drive-d");
        let drive_h = temp.0.join("drive-h");
        let files = [
            (drive_d.join("Genshin Impact Game").join("YuanShen.exe"), 4096usize),
            (drive_d.join("Star Rail Game").join("StarRail.exe"), 4096),
            (drive_d.join("ZenlessZoneZero Game").join("ZenlessZoneZero.exe"), 4096),
            (
                drive_d
                    .join("Neverness To Everness")
                    .join("Client/WindowsNoEditor/HT/Binaries/Win64")
                    .join("HTGame.exe"),
                4096,
            ),
            (drive_h.join("ForzaHorizon6").join("forzahorizon6.exe"), 4096),
            (
                drive_h
                    .join("GTA6")
                    .join("GAME/GTA6.Xbox.v1.0.2.1-CYBERLEEK")
                    .join("game_scarlett_master.exe"),
                8192,
            ),
            (drive_h.join("GTA6").join("VODKA").join("vodka.exe"), 1024),
            (
                drive_h
                    .join("LONGSHOT")
                    .join("LongshotLauncher-data/versions/aaa")
                    .join("Longshot.exe"),
                2048,
            ),
            (
                drive_h
                    .join("LONGSHOT")
                    .join("LongshotLauncher-data/versions/bbb")
                    .join("Longshot.exe"),
                4096,
            ),
            (drive_h.join("LONGSHOT").join("LongshotLauncher.exe"), 1024),
            (drive_h.join("UnrelatedTool").join("tool.exe"), 4096),
        ];
        for (path, size) in files {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, vec![0u8; size]).unwrap();
        }

        let mut entries = Vec::new();
        discover_known_installs_in(&[drive_d, drive_h], &mut entries);
        let exes: Vec<&str> = entries.iter().map(|entry| entry.exe.as_str()).collect();
        assert_eq!(entries.len(), 7, "exes = {exes:?}");
        for expected in [
            "yuanshen.exe",
            "starrail.exe",
            "zenlesszonezero.exe",
            "htgame.exe",
            "forzahorizon6.exe",
            "game_scarlett_master.exe",
            "longshot.exe",
        ] {
            assert!(exes.contains(&expected), "missing {expected}: {exes:?}");
        }
        assert!(!exes.contains(&"vodka.exe"));
        assert!(!exes.contains(&"longshotlauncher.exe"));
        assert!(entries.iter().all(|entry| !entry.path.contains("UnrelatedTool")));
        assert_eq!(
            entries
                .iter()
                .find(|entry| entry.exe == "yuanshen.exe")
                .map(|entry| entry.source.as_str()),
            Some("mihoyo")
        );
        assert_eq!(
            entries
                .iter()
                .find(|entry| entry.exe == "forzahorizon6.exe")
                .map(|entry| entry.source.as_str()),
            Some("local")
        );
    }
}