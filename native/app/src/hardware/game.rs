//! 前台游戏窗口白名单：同一 HWND/PID 快照完成判定，不混用两次前台读取。
//!
//! 只有明确登记的游戏进程、游戏引擎窗口类，或位于已知游戏库目录的进程，
//! 才允许进入全屏/窗口化渲染探测；其它程序一律按普通应用处理，不再依据
//! D3D/Vulkan 渲染活动把未知软件升级成“窗口化游戏”。
use windows_sys::Win32::Foundation::{CloseHandle, HWND, INVALID_HANDLE_VALUE};
// MonitorFromWindow/GetMonitorInfoW 不再使用：覆盖率分母改用 GetSystemMetrics
// （与 GetWindowRect 同为 DPI 逻辑坐标），避免 125%/150% 缩放下的物理/逻辑错配。
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetSystemMetrics, GetWindowRect, GetWindowThreadProcessId,
    IsWindowVisible, SM_CXSCREEN, SM_CYSCREEN,
};

/// 游戏进程白名单（不含 `.exe`，小写；允许 `-` 版本/变体后缀）。
///
/// 这里只登记明确是游戏的程序。未登记进程即使使用 D3D12/Vulkan 自绘窗口，
/// 也不会触发游戏贴靠；需要支持新游戏时在此添加进程名即可。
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
    "gta5",
    "gta5_enhanced",
    "rdr2",
    "htgame", // Neverness To Everness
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

/// 明确属于游戏引擎/游戏运行时的窗口类名（小写精确匹配）。
const GAME_WINDOW_CLASSES: &[&str] = &[
    "unitywndclass",
    "unrealwindow",
    "valve001",
    "grcwindow",
    "gamewindow",
    "sdl_app",
    "glfw30",
    "cryengine",
];

/// 已知游戏库/游戏安装目录标记（路径统一小写、反斜杠分隔）。
///
/// 只收录不会与启动器/普通软件重叠的游戏目录，避免把 Epic Games Launcher
/// 等普通程序重新放进白名单。
const GAME_LIBRARY_MARKERS: &[&str] = &[
    "\\steamapps\\common\\",
    "\\gog games\\",
    "\\xboxgames\\",
    "\\wegameapps\\",
    "\\rail_apps\\",
    "\\ubisoft game launcher\\games\\",
    "\\mihoyo launcher\\games\\",
    "\\hoyoplay\\games\\",
    "\\hoyoplay\\game\\",
    "\\neverness to everness\\client\\",
];

/// 游戏编辑器进程名：即使窗口类与游戏引擎相同，也不能按游戏贴靠。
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

/// 同一前台窗口的身份及游戏判定。
pub struct ForegroundSnapshot {
    pub pid: Option<u32>,
    pub is_game_active: bool,
    /// 前台是桌面/任务栏（没有普通应用窗口）；普通软件与游戏前台均为 false。
    pub desktop_active: bool,
    /// 白名单游戏窗口：允许采集层继续按实际渲染活动确认窗口化游戏。
    pub api_candidate: bool,
    hwnd: HWND,
}

impl ForegroundSnapshot {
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

/// 进程名是否在游戏白名单中（大小写无关，可带 `.exe` 或 `-` 变体后缀）。
fn is_known_game_name(name: &str) -> bool {
    let lower = name.trim().to_lowercase();
    let stem = lower.trim_end_matches(".exe");
    if is_game_editor_process(stem) {
        return false;
    }
    if GAME_PROCESSES.iter().any(|known| {
        stem == *known
            || stem
                .strip_prefix(known)
                .is_some_and(|rest| rest.starts_with('-'))
    }) {
        return true;
    }
    // Unreal 打包 shipping 构建的标准可执行文件名后缀。
    stem.ends_with("-win64-shipping") || stem.ends_with("-win64-shipping-")
}

fn is_game_window_class(class_name: &str) -> bool {
    let lower = class_name.to_ascii_lowercase();
    GAME_WINDOW_CLASSES.iter().any(|known| lower == *known)
}

fn is_game_library_path(path: &str) -> bool {
    let normalized = path.replace('/', "\\").to_lowercase();
    GAME_LIBRARY_MARKERS
        .iter()
        .any(|marker| normalized.contains(marker))
}

/// 白名单总闸：只有已登记进程、游戏引擎窗口类或游戏库目录里的进程才算游戏。
/// 所有未命中项一律为普通应用，绝不进入渲染探针。
fn is_whitelisted_game(process_name: &str, window_class: &str, image_path: &str) -> bool {
    let lower = process_name.trim().to_lowercase();
    let stem = lower.trim_end_matches(".exe");
    if is_game_editor_process(stem) {
        return false;
    }
    is_known_game_name(stem)
        || is_game_window_class(window_class)
        || is_game_library_path(image_path)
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

/// 只读取一次前台 HWND；基于同一个 PID、可见性与窗口矩形判断覆盖率。
pub fn foreground_snapshot() -> ForegroundSnapshot {
    unsafe {
        let hwnd = GetForegroundWindow();
        let mut snapshot = ForegroundSnapshot {
            pid: None,
            is_game_active: false,
            desktop_active: false,
            api_candidate: false,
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
        snapshot.desktop_active = window_class_name(hwnd)
            .is_some_and(|class| is_desktop_window_class(&class));
        let (is_game_active, api_candidate) = classify_window(hwnd, pid);
        snapshot.is_game_active = is_game_active;
        snapshot.api_candidate = api_candidate;
        snapshot
    }
}

/// 按窗口自身属性判断是否算游戏，不再要求“读完仍是前台”。
///
/// 覆盖率以该窗口覆盖的屏幕为分母：全屏游戏直接激活；窗口化白名单游戏交给
/// 渲染探针确认真实渲染活动；未知程序、游戏编辑器和读不到路径的进程一律不算。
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

fn classify_window(hwnd: HWND, pid: u32) -> (bool, bool) {
    unsafe {
        let Some(class) = window_class_name(hwnd) else {
            return (false, false);
        };
        let Some(path) = process_image_path(pid) else {
            return (false, false);
        };
        let Some(name) = image_file_name(&path) else {
            return (false, false);
        };
        if !is_whitelisted_game(&name, &class, &path) {
            return (false, false);
        }
        let mut rect = windows_sys::Win32::Foundation::RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if GetWindowRect(hwnd, &mut rect) == 0 {
            return (false, false);
        }
        let width = rect.right - rect.left;
        let height = rect.bottom - rect.top;
        // 用 GetSystemMetrics（逻辑桌面坐标）作分母，与 GetWindowRect 同一坐标系。
        classify_window_size(
            width,
            height,
            GetSystemMetrics(SM_CXSCREEN),
            GetSystemMetrics(SM_CYSCREEN),
        )
    }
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

    /// 进程白名单大小写、扩展名、变体后缀和编辑器排除。
    #[test]
    fn whitelist_process_filter() {
        for name in [
            "ZenlessZoneZero",
            "ZenlessZoneZero.exe",
            "YuanShen.exe",
            "GenshinImpact",
            "StarRail",
            "longshot",
            "GTA6.exe",
            "GTA5_Enhanced",
            "HTGame.exe",
            "BlackMyth-Win64-Shipping.exe",
            "League of Legends.exe",
        ] {
            assert!(is_known_game_name(name), "{name} should be whitelisted");
        }
        for name in [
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
            assert!(!is_known_game_name(name), "{name} must not be a game");
        }
    }

    /// 只接受游戏引擎/游戏运行时窗口类，普通软件窗口类永远不命中。
    #[test]
    fn whitelist_window_class_filter() {
        for class in [
            "UnityWndClass",
            "UnrealWindow",
            "Valve001",
            "grcWindow",
            "GameWindow",
            "SDL_app",
            "GLFW30",
        ] {
            assert!(is_game_window_class(class), "{class} should be a game engine class");
        }
        for class in [
            "Window Class",
            "Chrome_WidgetWin_1",
            "ArkeWindow",
            "CabinetWClass",
            "ApplicationFrameWindow",
            "Windows.UI.Core.CoreWindow",
            "HwndWrapper[Doubao.exe;;1234]",
            "Qt5QWindowIcon",
            "Zed::Window",
        ] {
            assert!(!is_game_window_class(class), "{class} must not be a game class");
        }
    }

    /// 游戏库目录只匹配明确的游戏安装路径，不把启动器/普通软件目录算进来。
    #[test]
    fn whitelist_game_library_paths() {
        for path in [
            r"C:\Program Files (x86)\Steam\steamapps\common\Some Game\game.exe",
            r"D:\SteamLibrary\steamapps\common\Some Game\bin\game.exe",
            r"D:\XboxGames\Some Game\Content\game.exe",
            r"D:\WeGameApps\Some Game\game.exe",
            r"C:\Program Files\miHoYo Launcher\games\Genshin Impact Game\YuanShen.exe",
            r"D:\Neverness To Everness\Client\WindowsNoEditor\HT\Binaries\Win64\HTGame.exe",
        ] {
            assert!(is_game_library_path(path), "{path} should match a game library");
        }
        for path in [
            r"C:\Users\Me\AppData\Local\Programs\Mister Download Manager\misterdownloadmanager.exe",
            r"C:\Users\Me\AppData\Local\Programs\Arke\arke.exe",
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
            r"C:\Program Files (x86)\Epic Games\Launcher\Portal\Binaries\Win64\EpicGamesLauncher.exe",
        ] {
            assert!(!is_game_library_path(path), "{path} must not be a game library path");
        }
    }

    /// 白名单总闸：未知 D3D 软件绝不进入游戏贴靠，已登记游戏/引擎/库目录仍可识别。
    #[test]
    fn whitelist_blocks_unknown_apps_but_keeps_games() {
        assert!(!is_whitelisted_game(
            "misterdownloadmanager.exe",
            "Window Class",
            r"C:\Users\16781\AppData\Local\Programs\Mister Download Manager\misterdownloadmanager.exe"
        ));
        assert!(!is_whitelisted_game(
            "arke.exe",
            "ArkeWindow",
            r"C:\Users\16781\AppData\Local\Programs\Arke\arke.exe"
        ));
        assert!(!is_whitelisted_game(
            "chrome.exe",
            "Chrome_WidgetWin_1",
            r"C:\Program Files\Google\Chrome\Application\chrome.exe"
        ));
        assert!(!is_whitelisted_game(
            "Game.exe",
            "Window Class",
            r"D:\MyApp\Game.exe"
        ));
        assert!(!is_whitelisted_game(
            "Unity.exe",
            "UnityWndClass",
            r"C:\Program Files\Unity\Editor\Unity.exe"
        ));
        assert!(is_whitelisted_game(
            "YuanShen.exe",
            "UnityWndClass",
            r"C:\Program Files\miHoYo Launcher\games\Genshin Impact Game\YuanShen.exe"
        ));
        assert!(is_whitelisted_game(
            "SomeGame.exe",
            "Window Class",
            r"D:\SteamLibrary\steamapps\common\Some Game\SomeGame.exe"
        ));
        assert!(is_whitelisted_game(
            "SomeGame.exe",
            "UnrealWindow",
            r"D:\SomeGame\SomeGame.exe"
        ));
        assert!(is_whitelisted_game(
            "longshot.exe",
            "Window Class",
            r"D:\Longshot\longshot.exe"
        ));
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