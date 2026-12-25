//! 前台游戏窗口启发式筛选：同一 HWND/PID 快照完成判定，不混用两次前台读取。
use windows_sys::Win32::Foundation::{CloseHandle, HWND, INVALID_HANDLE_VALUE};
// MonitorFromWindow/GetMonitorInfoW 不再使用：覆盖率分母改用 GetSystemMetrics
// （与 GetWindowRect 同为 DPI 逻辑坐标），避免 125%/150% 缩放下的物理/逻辑错配。
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetSystemMetrics, GetWindowLongW, GetWindowRect,
    GetWindowThreadProcessId, IsWindowVisible, IsZoomed, GWL_STYLE, SM_CXSCREEN, SM_CYSCREEN,
};

/// 已知非游戏进程；名单外仍依赖窗口覆盖率，不宣称完整游戏识别。
const NON_GAME_PROCESSES: &[&str] = &[
    "explorer",
    "arke",
    "chrome",
    "msedge",
    "electron",
    "firefox",
    "opera",
    "brave",
    "vivaldi",
    "iexplore",
    "safari",
    "thunderbird",
    "code",
    "devenv",
    "idea",
    "pycharm",
    "webstorm",
    "sublime_text",
    "atom",
    "notepad",
    "notepad++",
    "notepad3",
    "wordpad",
    "powershell",
    "pwsh",
    "cmd",
    "windowsterminal",
    "terminal",
    "wt",
    "gitbash",
    "bash",
    "sh",
    "discord",
    "discordcanary",
    "doubao",
    "doubaoapp",
    "bytedance",
    "qq",
    "qqnt",
    "tim",
    "wechat",
    "weixin",
    "wecom",
    "wxwork",
    "telegram",
    "slack",
    "dingtalk",
    "feishu",
    "lark",
    "zoom",
    "teams",
    "ms-teams",
    "skype",
    "wemeetapp",
    "tencentmeeting",
    "spotify",
    "qqmusic",
    "cloudmusic",
    "netease",
    "kugou",
    "kuwo",
    "bilibili",
    "douyin",
    "kuaishou",
    "iqiyi",
    "youku",
    "steam",
    "wegame",
    "gamepp",
    "gamepplite",
    "argus",
    "argus-admin",
    "overwolf",
    "curseforge",
    "deepseek harness",
    "deepseek",
    "harness",
    "dsh",
    "agent",
    "githubdesktop",
    "python",
    "pythonw",
    "node",
    "magpie",
    "fairy",
    "clash",
    "clash-verge",
    "verge-mihomo",
    "mihomo",
    "v2rayn",
    "v2ray",
    "sing-box",
    "nekoray",
    "taskmgr",
    "regedit",
    "mmc",
    "control",
    "settings",
    "systemsettings",
    "applicationframehost",
    "shellexperiencehost",
    "searchhost",
    "startmenuexperiencehost",
    "wps",
    "wpspdf",
    "winword",
    "excel",
    "powerpnt",
    "outlook",
    "onenote",
    "msaccess",
    "visio",
    "obs64",
    "obs32",
    "streamlabs",
    // 下载管理器：MDM 0.6.1 等会在下载界面使用 D3D12 渲染，
    // 不排除时渲染探针会把下载进度界面误判成窗口化游戏并贴到窗口顶部。
    "misterdownloadmanager",
    "neatdm",
    "idman",
    "fdm",
    "motrix",
    "qbittorrent",
    "transmission-qt",
    "thunder",
    "vlc",
    "potplayer",
    "potplayermini64",
    "mpv",
    "foobar2000",
    "aimp",
    "blender",
    "unity",
    "unrealeditor",
    "3dsmax",
    "maya",
    "houdini",
    "cinema 4d",
    "c4d",
    "substance_painter",
    "krita",
    "gimp",
    "photoshop",
    "illustrator",
    "premiere",
    "afterfx",
    "resolve",
    "davinci",
    "fusion",
    "wallpaper64",
    "wallpaper32",
    "lively",
    "translucenttb",
    "everything",
    "quicker",
    "utools",
    "snipaste",
    "sharex",
    "bandizip",
    "7zfm",
    "winrar",
    "honeyview",
    "obsidian",
    "notion",
    "typora",
    "sumatrapdf",
    "acrobat",
    "acrord32",
    "mspaint",
    "photos",
    "calculator",
    "calc",
    "vmware",
    "virtualbox",
    "vbox",
];

/// 常见桌面应用框架的窗口类名；命中后即使进程名未知也不按游戏贴靠。
const NON_GAME_WINDOW_CLASSES: &[&str] = &[
    "cabinetwclass",
    "arkewindow",
    "applicationframewindow",
    "windows.ui.core.corewindow",
    "shell_traywnd",
    "progman",
    "workerw",
    "mozillawindowclass",
    "sunawtframe",
    "sunawtdialog",
    "zed::window",
    "winuidesktopwin32windowclass",
    "flutter_runner_win32_window",
    "avalonia_window",
    "tauri window",
    "potplayer",
    "potplayermini64",
    "vlc",
    "notepad",
];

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
    /// 非全屏但属于未知/游戏类进程的可见窗口：允许采集层继续按实际渲染活动识别。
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

/// 读取进程名；不可读时不把未知进程强行判定成游戏。
fn process_name(pid: u32) -> Option<String> {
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
        std::path::Path::new(full)
            .file_name()
            .map(|name| name.to_string_lossy().to_lowercase())
    }
}

/// 检查固定非游戏名单，允许版本后缀但不误匹配任意同前缀游戏。
fn is_non_game_name(stem: &str) -> bool {
    let lower = stem.to_lowercase();
    let name = lower.trim_end_matches(".exe");
    NON_GAME_PROCESSES.iter().any(|known| {
        name == *known
            || (name.starts_with(known)
                && name.as_bytes().get(known.len()).copied() == Some(b'-'))
    })
}

/// 常见桌面应用/浏览器/编辑器框架的窗口类名：不把它们的合成器 D3D 活动当成游戏。
fn is_non_game_window_class(class_name: &str) -> bool {
    let lower = class_name.to_ascii_lowercase();
    NON_GAME_WINDOW_CLASSES.iter().any(|known| lower == *known)
        || lower.starts_with("chrome_widgetwin_")
        || lower.starts_with("hwndwrapper[")
        || lower.starts_with("windowsforms10.")
        || lower.starts_with("avalonia_")
        || (lower.starts_with("qt") && (lower.contains("qwindow") || lower.contains("qwidget")))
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

/// 按窗口自身属性判断是否算游戏，不再要求"读完仍是前台"。
///
/// 覆盖率以该窗口覆盖的**显示器**为分母（而不是主屏）：副屏全屏游戏等于覆盖，
/// 多显示器下也不会因为主屏尺寸不同而误判。进程名不可读、命中已知非游戏名单、
/// 矩形读不到，一律不算——不把未知硬判成游戏。
/// 覆盖率判定（纯函数，便于不依赖真实窗口即可测试）。
///
/// 分母与 `GetWindowRect` 必须同源（同为 DPI 逻辑坐标）：125%/150% 缩放下全屏
/// 独占游戏窗口矩形是逻辑值，与 `MonitorInfo.rcMonitor` 物理值不同源会误判。
/// 真正全屏游戏应覆盖整块物理屏幕；最大化桌面窗口只覆盖工作区（不含任务栏，
/// 高度通常约 96%），因此阈值必须高于 96% 而低于 100%，避免把普通最大化程序误判成游戏。
fn covers_screen(width: i32, height: i32, screen_width: i32, screen_height: i32) -> bool {
    if width <= 0 || height <= 0 || screen_width <= 0 || screen_height <= 0 {
        return false;
    }
    width as f32 / screen_width as f32 >= 0.98 && height as f32 / screen_height as f32 >= 0.98
}

/// 标准桌面窗口框架（标题栏 + 可调整边框）。
///
/// 现代桌面应用即使自绘标题栏，也通常保留 `WS_CAPTION | WS_THICKFRAME` 以获得
/// 系统阴影、贴靠与圆角；而游戏的全屏/无边框窗口通常是 `WS_POPUP` 且没有这组样式。
/// 只凭 D3D11/D3D12 活动或窗口铺满屏幕判断，会把 Arke 这类 DirectComposition
/// 文件管理器等桌面应用误判成游戏并贴到软件窗口顶边。
fn has_standard_desktop_frame(style: u32) -> bool {
    const WS_CAPTION_BITS: u32 = 0x00C0_0000;
    const WS_THICKFRAME_BITS: u32 = 0x0004_0000;
    style & WS_CAPTION_BITS == WS_CAPTION_BITS && style & WS_THICKFRAME_BITS != 0
}

/// 前台可见窗口的尺寸分类：返回（是否按全屏游戏激活，是否可交给渲染探针判定）。
/// 窗口化/无边框游戏不满足 98% 全屏覆盖时，只要窗口足够大、进程不在非游戏名单，
/// 且不具备标准桌面标题栏与可调整边框，仍允许采集层用实际 D3D/Vulkan/Present
/// 证据把它识别为游戏并贴靠其窗口顶部。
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
        if window_class_name(hwnd).is_some_and(|class| is_non_game_window_class(&class)) {
            return (false, false);
        }
        match process_name(pid) {
            Some(name) if !is_non_game_name(&name) => {}
            _ => return (false, false),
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
        // 最大化窗口属于桌面程序窗口形态（占据工作区、保留标题栏/边框），
        // 即使进程名未知且带 D3D 合成也不当成游戏，避免把 OSD 贴到普通程序顶边。
        if IsZoomed(hwnd) != 0 {
            return (false, false);
        }
        // 未最大化但保留标准标题栏与可调整边框的窗口同样是桌面软件（例如
        // 自绘标题栏的 DirectComposition 桌面应用被拉大到接近全屏），
        // 不进入全屏判定或渲染探针，防止其 D3D 活动被误判成窗口化游戏。
        if has_standard_desktop_frame(GetWindowLongW(hwnd, GWL_STYLE) as u32) {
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
/// 用在上层决定"这一轮是否沿用上一次的游戏结论"：同一个 HWND 才沿用。
/// 前台真的换成别的程序（别的窗口号）就绝不沿用，不拿旧数据冒充当前游戏。
pub fn still_foreground(last: &ForegroundSnapshot) -> bool {
    unsafe { std::ptr::eq(GetForegroundWindow(), last.hwnd) }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// 非游戏名单大小写、扩展名与版本后缀匹配。
    #[test]
    fn non_game_process_filter() {
        for name in [
            "DeepSeek Harness",
            "chrome",
            "msedge.exe",
            "Code",
            "explorer",
            "windowsterminal",
            "GamePPLite",
            "chrome-1234",
            "doubao",
            "Doubao.exe",
            "blender",
            "potplayermini64",
            "argus",
            "argus-admin.exe",
            "wps-123",
            "Arke.exe",
            "misterdownloadmanager.exe",
            "MisterDownloadManager",
            "neatdm",
            "idman.exe",
            "fdm",
            "motrix",
            "qbittorrent",
            "thunder.exe",
        ] {
            assert!(is_non_game_name(name));
        }
        for name in ["ZenlessZoneZero", "longshot", "Game"] {
            assert!(!is_non_game_name(name));
        }
    }
    /// 桌面应用常见窗口类是否被排除：浏览器/Electron、WPF、WinForms、Qt、UWP 等。
    #[test]
    fn non_game_window_class_filter() {
        for class in [
            "Chrome_WidgetWin_1",
            "Chrome_WidgetWin_0",
            "CabinetWClass",
            "ArkeWindow",
            "ApplicationFrameWindow",
            "Windows.UI.Core.CoreWindow",
            "HwndWrapper[Doubao.exe;;1234]",
            "WindowsForms10.Window.8.app.0.123",
            "Qt5QWindowIcon",
            "Qt6QWindowToolSaveBits",
            "SunAwtFrame",
            "PotPlayer",
            "Zed::Window",
            "WinUIDesktopWin32WindowClass",
            "FLUTTER_RUNNER_WIN32_WINDOW",
            "Avalonia_Window",
            "Tauri Window",
        ] {
            assert!(is_non_game_window_class(class), "{class} should be excluded");
        }
        for class in [
            "UnityWndClass",
            "UnrealWindow",
            "SDL_app",
            "GLFW30",
            "Valve001",
            "GameWindow",
        ] {
            assert!(!is_non_game_window_class(class), "{class} should remain a game candidate");
        }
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

    /// 渲染模式不消失的覆盖率语义：分母与窗口矩形同源（同为 DPI 逻辑坐标）。
    /// 125% 缩放下全屏独占游戏窗口矩形为逻辑值（1536×864 对逻辑桌面 1536×864），
    /// 应判定为覆盖全屏（旧实现拿物理 1920×1080 作分母得 0.80 误判为非全屏，
    /// 渲染模式字段被清空，即"识别到游戏进程就消失"）。
    #[test]
    fn coverage_uses_logical_screen_not_physical() {
        // 125% DPI：全屏独占游戏窗口逻辑 1536×864，逻辑桌面 1536×864 → 覆盖。
        assert!(covers_screen(1536, 864, 1536, 864));
        // 同窗口对物理桌面 1920×1080 → 0.80 不覆盖（旧错误路径）。
        assert!(!covers_screen(1536, 864, 1920, 1080));
        // 100% DPI 正常全屏。
        assert!(covers_screen(1920, 1080, 1920, 1080));
        // 最大化桌面窗口（含不可见边框）只覆盖工作区：约 96% 高度不算全屏游戏。
        assert!(!covers_screen(1938, 1038, 1920, 1080));
        assert!(!covers_screen(1920, 1017, 1920, 1080));
        // 非全屏窗口（半屏）不覆盖。
        assert!(!covers_screen(960, 540, 1920, 1080));
        // 零/负值一律不覆盖，不把未知硬判成游戏。
        assert!(!covers_screen(0, 0, 1920, 1080));
        assert!(!covers_screen(1920, 1080, 0, 0));
    }

    /// 窗口化前台窗口：全屏仍直接激活；普通大小窗口交给渲染探针；过小窗口忽略。
    #[test]
    fn windowed_candidate_requires_usable_window_size() {
        assert_eq!(classify_window_size(1536, 864, 1536, 864), (true, false));
        assert_eq!(classify_window_size(1280, 720, 1920, 1080), (false, true));
        assert_eq!(classify_window_size(1920, 1017, 1920, 1080), (false, true));
        assert_eq!(classify_window_size(1938, 1038, 1920, 1080), (false, true));
        assert_eq!(classify_window_size(319, 200, 1920, 1080), (false, false));
        assert_eq!(classify_window_size(320, 199, 1920, 1080), (false, false));
        assert_eq!(classify_window_size(320, 200, 1920, 1080), (false, true));
        assert_eq!(classify_window_size(0, 0, 1920, 1080), (false, false));
    }

    /// 标准桌面框架（标题栏 + 可调整边框）绝不能被渲染探针误判为游戏；
    /// 全屏/无边框游戏常见的 WS_POPUP 样式仍保留游戏候选资格。
    #[test]
    fn standard_desktop_frame_is_never_a_game_candidate() {
        // Arke 实测窗口样式（最小化时含 WS_MINIMIZE）与普通可调整窗口。
        assert!(has_standard_desktop_frame(0x34C7_0000));
        assert!(has_standard_desktop_frame(0x16CF_0000));
        // 原神全屏：WS_POPUP | WS_VISIBLE | WS_CLIPSIBLINGS | WS_CLIPCHILDREN。
        assert!(!has_standard_desktop_frame(0x9602_0000));
        // 无边框窗口（WS_POPUP + WS_VISIBLE）与无标题栏工具窗。
        assert!(!has_standard_desktop_frame(0x9000_0000));
        assert!(!has_standard_desktop_frame(0x1000_0000));
        // 只有标题栏或只有可调整边框都不算标准桌面窗口。
        assert!(!has_standard_desktop_frame(0x10C0_0000));
        assert!(!has_standard_desktop_frame(0x1004_0000));
    }
}
