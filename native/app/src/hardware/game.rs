//! 前台游戏窗口白名单：仅内置游戏名单与用户确认的 exe 才按游戏处理。
//!
//! 窗口类、全屏、D3D/Vulkan 渲染活动与 `-Win64-Shipping` 后缀都只用于生成
//! “疑似游戏”提示，绝不直接触发贴靠；未知软件一律按普通应用处理。
use std::collections::HashSet;
use windows_sys::Win32::Foundation::{CloseHandle, HWND, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetSystemMetrics, GetWindowRect, GetWindowThreadProcessId,
    IsWindowVisible, SM_CXSCREEN, SM_CYSCREEN,
};

use super::types::{normalize_exe_stem, normalize_game_path, GameWhitelistEntry};

/// 内置游戏进程白名单（不含 `.exe`，小写；允许 `-` 版本/变体后缀）。
///
/// 这里只登记明确是游戏的程序。未登记进程即使使用 D3D12/Vulkan 自绘窗口，
/// 也不会触发游戏贴靠；更多游戏由用户白名单与本机游戏库候选补充。
const GAME_PROCESSES: &[&str] = &[
    // 本机实际游玩的游戏
    "zenlesszonezero",
    "genshinimpact",
    "yuanshen",
    "starrail",
    "longshot",
    "gta6",
    "gta6_enhanced",
    "playgta6",
    "game_scarlett_master", // GTA6（Scarlett 构建实际 exe）
    "gta5",
    "gta5_enhanced",
    "rdr2",
    "htgame", // Neverness To Everness
    "forzahorizon6",
    // 常见 PC 游戏
    "cyberpunk2077",
    "eldenring",
    "armoredcore6",
    "sekiro",
    "darksouls3",
    "darksouls2",
    "darksoulsremastered",
    "witcher3",
    "bg3",
    "bg3_dx11",
    "baldursgate3",
    "horizonzerodawn",
    "forzahorizon5",
    "forzahorizon4",
    "fh5",
    "fh4",
    "overwatch",
    "destiny2",
    "warframe",
    "ffxiv_dx11",
    "ffxiv",
    "cs2",
    "csgo",
    "dota2",
    "l4d2",
    "left4dead2",
    "gmod",
    "garrysmod",
    "portal2",
    "r5apex",
    "apexlegends",
    "pubg",
    "helldivers2",
    "palworld",
    "terraria",
    "stardewvalley",
    "hollow_knight",
    "hades",
    "hades2",
    "deadcells",
    "cuphead",
    "lostark",
    "diabloiv",
    "diablo iv",
    "pathofexile",
    "pathofexile2",
    "poe2",
    "monsterhunterworld",
    "monsterhunterwilds",
    "mhw",
    "mhwilds",
    "re2",
    "re3",
    "re4",
    "re4_dx12",
    "dmc5",
    "streetfighter6",
    "tekken8",
    "sims4",
    "thesims4",
    "eafc24",
    "fc24",
    "fc25",
    "minecraft.windows",
    "robloxplayerbeta",
    "fortniteclient-win64-shipping",
    "valorant-win64-shipping",
    "league of legends",
];

/// 游戏引擎常见窗口类：只用来提示“疑似游戏”，不再单独作为游戏白名单。
const CANDIDATE_WINDOW_CLASSES: &[&str] = &[
    "unitywndclass",
    "unrealwindow",
    "valve001",
    "grcwindow",
    "gamewindow",
    "sdl_app",
    "glfw30",
    "cryengine",
];

/// 游戏编辑器进程名：即使窗口类与游戏引擎相同，也不能按游戏贴靠或提示。
const GAME_EDITOR_PROCESSES: &[&str] = &["unity", "unrealeditor", "ue4editor", "ue5editor"];

/// 桌面壳窗口类：点击桌面/任务栏、打开托盘溢出/开始菜单/任务视图等系统表面时
/// 前台按桌面场景处理（不识别为游戏）。非游戏 OSD 统一直接贴屏幕顶部居中，
/// 不锚定软件窗口，也不缩进托盘弹窗。
const DESKTOP_WINDOW_CLASSES: &[&str] = &[
    "progman",
    "workerw",
    "shell_traywnd",
    "shell_secondarytraywnd",
    "notifyiconoverflowwindow",
    "toplevelwindowforoverflowxamlisland",
    "xamlexplorerhostislandwindow",
    "windows.ui.core.corewindow",
    "xaml_windowedpopupclass",
    "popuphost",
    "multitaskingviewframe",
    "tasklistthumbnailwnd",
    "taskswitcherwnd",
    "foregroundstaging",
];

/// 用户确认的游戏白名单，按完整映像路径/无路径 exe 名匹配。
#[derive(Debug, Clone, Default)]
pub struct GamePolicy {
    paths: HashSet<String>,
    names: HashSet<String>,
}

impl GamePolicy {
    /// 从设置里的用户/已启用条目构造匹配策略；编辑器进程永远排除。
    pub fn from_entries(entries: &[GameWhitelistEntry]) -> Self {
        let mut policy = Self::default();
        for entry in entries {
            let stem = normalize_exe_stem(&entry.exe);
            if stem.is_empty() || is_game_editor_process(&stem) {
                continue;
            }
            let path = normalize_game_path(&entry.path);
            if !path.is_empty() {
                policy.paths.insert(path);
            } else {
                policy.names.insert(stem);
            }
        }
        policy
    }

    /// 进程是否允许按游戏处理：内置名单，或完整路径/无路径 exe 命中用户白名单。
    pub fn allows(&self, process_name: &str, image_path: &str) -> bool {
        let stem = normalize_exe_stem(process_name);
        if stem.is_empty() || is_game_editor_process(&stem) {
            return false;
        }
        if is_builtin_game_name(&stem) {
            return true;
        }
        if !image_path.trim().is_empty()
            && self.paths.contains(&normalize_game_path(image_path))
        {
            return true;
        }
        self.names.contains(&stem)
    }
}

/// 最近一次非本程序前台应用的信息，用于设置页“加入最近应用”与疑似游戏提示。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForegroundApp {
    pub pid: u32,
    pub exe: String,
    pub path: String,
    pub name: String,
}

/// 同一前台窗口的身份及游戏判定。
pub struct ForegroundSnapshot {
    pub pid: Option<u32>,
    pub is_game_active: bool,
    /// 前台是桌面/任务栏（没有普通应用窗口）；普通软件与游戏前台均为 false。
    pub desktop_active: bool,
    /// 白名单游戏窗口：允许采集层继续按实际渲染活动确认窗口化游戏。
    pub api_candidate: bool,
    /// 未知但具备强游戏特征的窗口，仅用于提示，绝不触发贴靠。
    pub candidate: bool,
    pub process_name: Option<String>,
    pub image_path: Option<String>,
    pub window_class: Option<String>,
    hwnd: HWND,
}

impl ForegroundSnapshot {
    /// 把当前前台窗口整理成可显示/可加入白名单的应用信息。
    pub fn app(&self) -> Option<ForegroundApp> {
        let pid = self.pid?;
        let exe = self.process_name.clone()?;
        let path = self.image_path.clone()?;
        let name = normalize_exe_stem(&exe);
        let display = if name.is_empty() { exe.clone() } else { name };
        Some(ForegroundApp {
            pid,
            exe,
            path,
            name: display,
        })
    }

    /// 发布前检查采样目标是否仍是前台**进程**。
    ///
    /// 只比对进程（PID），不比对窗口句柄：全屏独占游戏在切换前台的瞬间，前台
    /// 窗口可能短暂变成系统遮罩窗口（DWM 默认窗口），但进程没变。只要进程还是
    /// 当初采样的那个游戏，就认为目标没切走；真正切到别的程序（PID 变了）才作废。
    /// 旧实现要求窗口句柄也相等，导致全屏游戏切前台那一帧把渲染模式字段清空。
    pub fn still_current(&self) -> bool {
        let Some(target) = self.pid else {
            return false;
        };
        unsafe {
            let current = GetForegroundWindow();
            if current.is_null() {
                return false;
            }
            let mut pid = 0;
            GetWindowThreadProcessId(current, &mut pid);
            pid != 0 && pid == target
        }
    }
}

/// 读取完整进程映像路径；不可读时返回 None（未知进程绝不判成游戏）。
fn process_image_path(pid: u32) -> Option<String> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() || handle == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut length = buf.len() as u32;
        let mut ok =
            QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut length);
        let full = if ok != 0 && length > 0 {
            String::from_utf16_lossy(&buf[..length as usize])
        } else if ok == 0 && windows_sys::Win32::Foundation::GetLastError() == 122 {
            // 路径超过 1024 个 UTF-16 单元（深层目录/长路径）时按最大路径长度重试一次。
            let mut big = vec![0u16; 32_768];
            length = big.len() as u32;
            ok = QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                big.as_mut_ptr(),
                &mut length,
            );
            if ok == 0 || length == 0 {
                CloseHandle(handle);
                return None;
            }
            String::from_utf16_lossy(&big[..length as usize])
        } else {
            CloseHandle(handle);
            return None;
        };
        CloseHandle(handle);
        if length == 0 {
            return None;
        }
        let full = full.trim_end_matches('\0');
        Some(full.to_string())
    }
}

fn image_file_name(path: &str) -> Option<String> {
    std::path::Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().to_lowercase())
}

fn is_game_editor_process(name: &str) -> bool {
    GAME_EDITOR_PROCESSES.iter().any(|editor| {
        name == *editor
            || name
                .strip_prefix(editor)
                .is_some_and(|rest| rest.starts_with('-'))
    })
}

/// 设置页添加白名单前的显式拒绝规则：游戏引擎编辑器永远不是游戏。
pub fn is_excluded_game_exe(name: &str) -> bool {
    let stem = normalize_exe_stem(name);
    stem.is_empty() || is_game_editor_process(&stem)
}

/// 进程名是否在内置游戏名单中（大小写无关，可带 `.exe` 或 `-` 变体后缀）。
pub fn is_builtin_game_name(name: &str) -> bool {
    let stem = normalize_exe_stem(name);
    if is_game_editor_process(&stem) {
        return false;
    }
    GAME_PROCESSES.iter().any(|known| {
        stem == *known
            || stem
                .strip_prefix(known)
                .is_some_and(|rest| rest.starts_with('-'))
    })
}

fn is_candidate_window_class(class_name: &str) -> bool {
    let lower = class_name.to_ascii_lowercase();
    CANDIDATE_WINDOW_CLASSES.iter().any(|known| lower == *known)
}

fn is_unreal_shipping_name(process_name: &str) -> bool {
    normalize_exe_stem(process_name).ends_with("-win64-shipping")
}

/// 未知程序是否具备“疑似游戏”的特征：只提示，不贴靠。
fn is_unknown_game_candidate(
    process_name: &str,
    window_class: &str,
    width: i32,
    height: i32,
) -> bool {
    if width < 320 || height < 200 || is_excluded_game_exe(process_name) {
        return false;
    }
    is_candidate_window_class(window_class) || is_unreal_shipping_name(process_name)
}

fn is_desktop_window_class(class_name: &str) -> bool {
    let lower = class_name.to_ascii_lowercase();
    DESKTOP_WINDOW_CLASSES.iter().any(|known| lower == *known)
}

/// 当前前台是否桌面场景（无焦点窗口、桌面或任务栏）。
pub fn is_desktop_foreground() -> bool {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return true;
        }
        window_class_name(hwnd).is_some_and(|class| is_desktop_window_class(&class))
    }
}

unsafe fn window_class_name(hwnd: HWND) -> Option<String> {
    let mut buf = [0u16; 256];
    let len = GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
    (len > 0).then(|| String::from_utf16_lossy(&buf[..len as usize]))
}

/// 读取一次前台窗口：同一 HWND/PID/窗口类完成桌面、白名单与候选判定。
pub fn foreground_snapshot_with_policy(policy: &GamePolicy) -> ForegroundSnapshot {
    unsafe {
        let hwnd = GetForegroundWindow();
        let mut snapshot = ForegroundSnapshot {
            pid: None,
            is_game_active: false,
            desktop_active: false,
            api_candidate: false,
            candidate: false,
            process_name: None,
            image_path: None,
            window_class: None,
            hwnd,
        };
        if hwnd.is_null() || IsWindowVisible(hwnd) == 0 {
            snapshot.desktop_active = hwnd.is_null();
            return snapshot;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 || pid == std::process::id() {
            return snapshot;
        }
        snapshot.pid = Some(pid);
        let class = window_class_name(hwnd);
        snapshot.window_class = class.clone();
        snapshot.desktop_active = class
            .as_deref()
            .is_some_and(is_desktop_window_class);
        if snapshot.desktop_active {
            return snapshot;
        }
        let Some(path) = process_image_path(pid) else {
            return snapshot;
        };
        let Some(name) = image_file_name(&path) else {
            return snapshot;
        };
        snapshot.process_name = Some(name.clone());
        snapshot.image_path = Some(path.clone());
        let mut rect = windows_sys::Win32::Foundation::RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if GetWindowRect(hwnd, &mut rect) == 0 {
            return snapshot;
        }
        let width = rect.right - rect.left;
        let height = rect.bottom - rect.top;
        // 用 GetSystemMetrics（逻辑桌面坐标）作分母，与 GetWindowRect 同一坐标系。
        let screen_width = GetSystemMetrics(SM_CXSCREEN);
        let screen_height = GetSystemMetrics(SM_CYSCREEN);
        if policy.allows(&name, &path) {
            let (is_game_active, api_candidate) =
                classify_window_size(width, height, screen_width, screen_height);
            snapshot.is_game_active = is_game_active;
            snapshot.api_candidate = api_candidate;
        } else if is_unknown_game_candidate(
            &name,
            class.as_deref().unwrap_or(""),
            width,
            height,
        ) {
            snapshot.candidate = true;
        }
        snapshot
    }
}

/// 内置白名单版本的兼容入口（诊断与测试）。
pub fn foreground_snapshot() -> ForegroundSnapshot {
    foreground_snapshot_with_policy(&GamePolicy::default())
}

/// 按窗口自身属性判断是否算游戏，不再要求“读完仍是前台”。
///
/// 覆盖率以该窗口覆盖的屏幕为分母：全屏白名单游戏直接激活；窗口化白名单游戏
/// 交给渲染探针确认真实渲染活动；未知程序、游戏编辑器和读不到路径的进程一律不算。
fn covers_screen(width: i32, height: i32, screen_width: i32, screen_height: i32) -> bool {
    if width <= 0 || height <= 0 || screen_width <= 0 || screen_height <= 0 {
        return false;
    }
    width as f32 / screen_width as f32 >= 0.98 && height as f32 / screen_height as f32 >= 0.98
}

/// 白名单游戏的尺寸分类：返回（是否按全屏游戏激活，是否可交给渲染探针判定）。
fn classify_window_size(
    width: i32,
    height: i32,
    screen_width: i32,
    screen_height: i32,
) -> (bool, bool) {
    if covers_screen(width, height, screen_width, screen_height) {
        return (true, false);
    }
    (false, width >= 320 && height >= 200)
}

/// 采集之间的过渡帧：读到的窗口已不是前台，但它恰是最近确认的游戏窗口。
///
/// 用在上层决定“这一轮是否沿用上一次的游戏结论”：同一个 HWND 才沿用。
/// 前台真的换成别的程序（别的窗口号）就绝不沿用，不拿旧数据冒充当前游戏。
pub fn still_foreground(last: &ForegroundSnapshot) -> bool {
    unsafe { std::ptr::eq(GetForegroundWindow(), last.hwnd) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy_with(entries: &[(&str, &str)]) -> GamePolicy {
        let entries: Vec<GameWhitelistEntry> = entries
            .iter()
            .map(|(exe, path)| GameWhitelistEntry {
                exe: (*exe).into(),
                path: (*path).into(),
                name: String::new(),
                source: "manual".into(),
            })
            .collect();
        GamePolicy::from_entries(&entries)
    }

    /// 内置游戏名单大小写、扩展名、变体后缀和编辑器排除。
    #[test]
    fn builtin_whitelist_process_filter() {
        for name in [
            "ZenlessZoneZero",
            "ZenlessZoneZero.exe",
            "YuanShen.exe",
            "GenshinImpact",
            "StarRail",
            "longshot",
            "GTA6.exe",
            "game_scarlett_master.exe",
            "ForzaHorizon6.exe",
            "GTA5_Enhanced",
            "HTGame.exe",
            "League of Legends.exe",
        ] {
            assert!(is_builtin_game_name(name), "{name} should be built in");
        }
        for name in [
            "BlackMyth-Win64-Shipping.exe",
            "misterdownloadmanager",
            "Mister Download Manager.exe",
            "chrome",
            "explorer",
            "Doubao.exe",
            "arke",
            "argus",
            "nanostat-native-prototype.exe",
            "Unity",
            "UnrealEditor.exe",
            "UE5Editor.exe",
        ] {
            assert!(!is_builtin_game_name(name), "{name} must not be built in");
        }
    }

    /// 窗口类不再直接放行未知程序；只有 exe 白名单与用户路径命中才算游戏。
    #[test]
    fn policy_requires_builtin_or_confirmed_exe() {
        let default = GamePolicy::default();
        assert!(!default.allows(
            "SomeGame.exe",
            r"D:\SteamLibrary\steamapps\common\Some Game\SomeGame.exe"
        ));
        assert!(!default.allows(
            "misterdownloadmanager.exe",
            r"C:\Apps\Mister Download Manager\misterdownloadmanager.exe"
        ));
        assert!(default.allows(
            "YuanShen.exe",
            r"C:\Program Files\miHoYo Launcher\games\Genshin Impact Game\YuanShen.exe"
        ));

        let policy = policy_with(&[(
            "SomeGame.exe",
            r"D:\MyApp\SomeGame.exe",
        )]);
        assert!(policy.allows("SomeGame.exe", r"d:/myapp/somegame.exe"));
        assert!(!policy.allows("SomeGame.exe", r"D:\Other\SomeGame.exe"));
        assert!(default.allows("longshot.exe", r"D:\Longshot\longshot.exe"));
    }

    /// 无路径旧配置按 exe 名兜底，编辑器永远不可加入。
    #[test]
    fn policy_name_fallback_and_editor_exclusion() {
        let policy = policy_with(&[
            ("CustomGame.exe", ""),
            ("Unity.exe", r"C:\Program Files\Unity\Editor\Unity.exe"),
            ("UnrealEditor.exe", r"C:\Program Files\Epic Games\UE_5\UnrealEditor.exe"),
        ]);
        assert!(policy.allows("CustomGame.exe", r"E:\Portable\CustomGame.exe"));
        assert!(!policy.allows("Unity.exe", r"C:\Program Files\Unity\Editor\Unity.exe"));
        assert!(!policy.allows(
            "UnrealEditor.exe",
            r"C:\Program Files\Epic Games\UE_5\UnrealEditor.exe"
        ));
        assert!(is_excluded_game_exe("Unity.exe"));
        assert!(is_excluded_game_exe("UE5Editor"));
        assert!(!is_excluded_game_exe("YuanShen.exe"));
    }

    /// 引擎窗口类与 shipping 后缀只产生“疑似”提示，未知普通软件不会触发。
    #[test]
    fn unknown_candidates_are_signal_only() {
        for (name, class) in [
            ("UnknownGame.exe", "UnityWndClass"),
            ("SomeEditorBuild-Win64-Shipping.exe", "Window Class"),
            ("widget.exe", "SDL_app"),
            ("game.exe", "UnrealWindow"),
            ("game.exe", "GLFW30"),
        ] {
            assert!(
                is_unknown_game_candidate(name, class, 1280, 720),
                "{name}/{class} should be a candidate"
            );
        }
        for (name, class) in [
            ("misterdownloadmanager.exe", "Window Class"),
            ("chrome.exe", "Chrome_WidgetWin_1"),
            ("Unity.exe", "UnityWndClass"),
            ("UnrealEditor.exe", "UnrealWindow"),
            ("game.exe", "Window Class"),
        ] {
            assert!(
                !is_unknown_game_candidate(name, class, 1280, 720),
                "{name}/{class} must not be a candidate"
            );
        }
        assert!(!is_unknown_game_candidate("UnknownGame.exe", "UnityWndClass", 319, 200));
        assert!(!is_unknown_game_candidate("UnknownGame.exe", "UnityWndClass", 0, 0));
    }

    /// 桌面壳窗口类与普通应用区分。
    #[test]
    fn desktop_window_class_filter() {
        for class in [
            "Progman",
            "WorkerW",
            "Shell_TrayWnd",
            "Shell_SecondaryTrayWnd",
            "NotifyIconOverflowWindow",
            "TopLevelWindowForOverflowXamlIsland",
            "XamlExplorerHostIslandWindow",
            "Windows.UI.Core.CoreWindow",
            "MultitaskingViewFrame",
            "ForegroundStaging",
        ] {
            assert!(is_desktop_window_class(class), "{class} should be treated as desktop");
        }
        for class in ["CabinetWClass", "Zed::Window", "NanoStat"] {
            assert!(!is_desktop_window_class(class), "{class} is not desktop");
        }
    }

    /// 覆盖率语义：分母与窗口矩形同源（同为 DPI 逻辑坐标）。
    /// 125% 缩放下全屏独占游戏窗口矩形为逻辑值（1536×864 对逻辑桌面 1536×864），
    /// 应判定为覆盖全屏；最大化桌面窗口只覆盖工作区，不算全屏。
    #[test]
    fn coverage_uses_logical_screen_not_physical() {
        assert!(covers_screen(1536, 864, 1536, 864));
        assert!(!covers_screen(1536, 864, 1920, 1080));
        assert!(covers_screen(1920, 1080, 1920, 1080));
        assert!(!covers_screen(1938, 1038, 1920, 1080));
        assert!(!covers_screen(1920, 1017, 1920, 1080));
        assert!(!covers_screen(960, 540, 1920, 1080));
        assert!(!covers_screen(0, 0, 1920, 1080));
        assert!(!covers_screen(1920, 1080, 0, 0));
    }

    /// 白名单窗口尺寸分类：全屏直接激活；普通窗口交给渲染探针；过小窗口忽略。
    #[test]
    fn windowed_candidate_requires_usable_window_size() {
        assert_eq!(classify_window_size(1536, 864, 1536, 864), (true, false));
        assert_eq!(classify_window_size(1280, 720, 1920, 1080), (false, true));
        assert_eq!(classify_window_size(320, 200, 1920, 1080), (false, true));
        assert_eq!(classify_window_size(319, 200, 1920, 1080), (false, false));
        assert_eq!(classify_window_size(0, 0, 1920, 1080), (false, false));
    }
}