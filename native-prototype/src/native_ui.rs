//! Small native-only adapters for UI preferences and explicit user actions.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
#[derive(Default, Serialize, Deserialize)]
struct Preferences {
    #[serde(default)]
    theme: String,
}
#[derive(Clone)]
pub struct ThemeStore {
    path: PathBuf,
    pub mode: i32,
}
impl ThemeStore {
    /// 从配置目录读取主题偏好。
    ///
    /// 参数：`directory` 为本实例的配置目录，偏好文件固定为其中的 `ui-preferences.json`。
    /// 返回：已载入模式的 `ThemeStore`；文件缺失、损坏或值非法时一律退回深色（0）。
    /// 注意：本函数只读，不会创建目录或写入文件。
    pub fn open(directory: &Path) -> Self {
        let path = directory.join("ui-preferences.json");
        let mode = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str::<Preferences>(&s).ok())
            .map(|p| match p.theme.as_str() {
                "light" => 1,
                "system" => 2,
                "dark" => 0,
                _ => 0,
            })
            .unwrap_or(0);
        Self { path, mode }
    }
    /// 切换并持久化主题模式。
    ///
    /// 参数：`mode` 取 0 深色 / 1 浅色 / 2 跟随系统。
    /// 返回：保存成功为 `Ok`；模式非法或落盘失败时返回中文错误文本。
    /// 副作用：先更新内存中的模式（立即生效），再以临时文件 + rename 原子写入偏好文件。
    /// 注意：只写本实例的偏好文件；写入失败不会破坏上一份完整配置，但当前切换仍生效。
    pub fn change(&mut self, mode: i32) -> Result<(), String> {
        if !(0..=2).contains(&mode) {
            return Err("无效的主题模式".into());
        }
        self.mode = mode;
        let parent = self.path.parent().ok_or("主题路径错误")?;
        std::fs::create_dir_all(parent)
            .map_err(|_| "主题保存失败，当前切换仅本次生效。".to_string())?;
        let name = match mode {
            1 => "light",
            2 => "system",
            _ => "dark",
        };
        let value = serde_json::to_vec_pretty(&Preferences { theme: name.into() })
            .map_err(|e| e.to_string())?;
        // Own preference file only; preserve the last complete preference on failure.
        let resolved = std::fs::canonicalize(parent)
            .map_err(|_| "主题保存失败，当前切换仅本次生效。".to_string())?;
        let destination = resolved.join("ui-preferences.json");
        let temporary = resolved.join(format!(
            ".ui-{}-{}.tmp",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temporary)
            .map_err(|_| "主题保存失败，当前切换仅本次生效。".to_string())?;
        let result = file.write_all(&value).and_then(|_| file.sync_all());
        drop(file);
        let result = result.and_then(|_| std::fs::rename(&temporary, &destination));
        if result.is_err() && temporary.parent() == Some(resolved.as_path()) {
            let _ = std::fs::remove_file(&temporary);
        }
        result.map_err(|_| "主题保存失败，当前切换仅本次生效。".into())
    }
    /// 把当前主题模式解析为实际是否为深色。
    ///
    /// 返回：模式为 2（跟随系统）时实时查询系统设置，其余模式直接返回固定值。
    pub fn actual_dark(&self) -> bool {
        match self.mode {
            1 => false,
            2 => system_dark(),
            _ => true,
        }
    }
}
/// 查询 Windows 当前是否为深色应用模式。
///
/// 返回：注册表 `AppsUseLightTheme == 0` 时为 `true`（深色）；查询失败或长度异常按深色处理。
/// 注意：只读注册表，不修改系统主题。
pub fn system_dark() -> bool {
    use windows::core::w;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
    let mut value = 1u32;
    let mut bytes = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut value as *mut u32).cast()),
            Some(&mut bytes),
        )
    };
    system_dark_from_query(status.0, bytes, value)
}

/// Interpret a registry query without touching the registry; invalid results default to dark.
fn system_dark_from_query(status: u32, bytes: u32, value: u32) -> bool {
    status != 0 || bytes != std::mem::size_of::<u32>() as u32 || value == 0
}

/// The UI font family the operating system reports for message boxes.
///
/// Both the Slint preview and the Win32 OSD ask Windows for this value instead
/// of hard-coding a family name, so a user who changes the system font gets the
/// same face in the app and in the overlay. `Segoe UI` is only the fallback when
/// `SystemParametersInfoW` refuses the query.
pub fn system_ui_font_family() -> String {
    use windows::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, NONCLIENTMETRICSW, SPI_GETNONCLIENTMETRICS,
        SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    };
    let mut metrics = NONCLIENTMETRICSW {
        cbSize: std::mem::size_of::<NONCLIENTMETRICSW>() as u32,
        ..Default::default()
    };
    let status = unsafe {
        SystemParametersInfoW(
            SPI_GETNONCLIENTMETRICS,
            metrics.cbSize,
            Some((&mut metrics as *mut NONCLIENTMETRICSW).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    if status.is_err() {
        return "Segoe UI".into();
    }
    let face: Vec<u16> = metrics
        .lfMessageFont
        .lfFaceName
        .into_iter()
        .take_while(|unit| *unit != 0)
        .collect();
    if face.is_empty() {
        return "Segoe UI".into();
    }
    String::from_utf16_lossy(&face)
}
/// Usable area `(x, y, width, height)` of the primary monitor, excluding the taskbar.
///
/// The main window sizes itself against this so it never opens larger than the
/// screen: a fixed 1380×800 window does not fit a 1366×768 laptop once the
/// taskbar and title bar are taken into account.
pub fn primary_work_area() -> Option<(i32, i32, i32, i32)> {
    use windows::Win32::Foundation::{BOOL, FALSE, LPARAM, RECT, TRUE};
    use windows::Win32::Graphics::Gdi::{
        EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
    };
    use windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;
    unsafe extern "system" fn callback(
        monitor: HMONITOR,
        _dc: HDC,
        _rect: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        let out = &mut *(data.0 as *mut Option<(i32, i32, i32, i32)>);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(monitor, &mut info).as_bool() && info.dwFlags & MONITORINFOF_PRIMARY != 0
        {
            let r = info.rcWork;
            *out = Some((r.left, r.top, r.right - r.left, r.bottom - r.top));
            return FALSE;
        }
        TRUE
    }
    let mut found: Option<(i32, i32, i32, i32)> = None;
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(callback),
            LPARAM((&mut found as *mut Option<(i32, i32, i32, i32)>) as isize),
        );
    }
    found
}

/// Physical bounds `(x, y, width, height)` of the primary monitor.
///
/// The main window is centred on this rectangle before its first show so the
/// app opens in the middle of the screen instead of wherever the window manager
/// decides. Uses the full monitor rect (not the work area) so a taskbar does not
/// shift the window off-centre; the OS clamps it into the work area anyway.
pub fn primary_monitor_rect() -> Option<(i32, i32, i32, i32)> {
    use windows::Win32::Foundation::{BOOL, FALSE, LPARAM, RECT, TRUE};
    use windows::Win32::Graphics::Gdi::{
        EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
    };
    use windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;
    unsafe extern "system" fn callback(
        monitor: HMONITOR,
        _dc: HDC,
        _rect: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        let out = &mut *(data.0 as *mut Option<(i32, i32, i32, i32)>);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(monitor, &mut info).as_bool() && info.dwFlags & MONITORINFOF_PRIMARY != 0
        {
            let r = info.rcMonitor;
            *out = Some((r.left, r.top, r.right - r.left, r.bottom - r.top));
            return FALSE; // Stop enumerating: the primary monitor is found.
        }
        TRUE
    }
    let mut found: Option<(i32, i32, i32, i32)> = None;
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(callback),
            LPARAM((&mut found as *mut Option<(i32, i32, i32, i32)>) as isize),
        );
    }
    found
}

/// 把文本写入 Windows 剪贴板（UTF-16）。
///
/// 参数：`text` 为要复制的文本，内部补 NUL 结尾。
/// 返回：成功为 `Ok`；NanoStat 窗口不在前台、剪贴板被占用或内存分配失败时返回中文错误。
/// 副作用：会清空并改写系统剪贴板内容。
/// 注意：必须用本进程的前台窗口作为剪贴板所有者——以 NULL 打开会清掉所有权并让写入失败。
pub fn copy_text(text: &str) -> Result<(), String> {
    use windows::Win32::Foundation::{GlobalFree, HANDLE};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    let data: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
    // A valid owner window is required: OpenClipboard(NULL) followed by
    // EmptyClipboard clears ownership and makes SetClipboardData fail. Only
    // use a foreground HWND that belongs to this app; never assign clipboard
    // ownership to an unrelated foreground process.
    let hwnd = unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() };
    let mut owner_pid = 0u32;
    unsafe {
        windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(
            hwnd,
            Some(&mut owner_pid),
        );
    }
    if owner_pid != std::process::id() {
        return Err("复制失败：NanoStat 窗口未处于前台".into());
    }
    unsafe {
        OpenClipboard(Some(hwnd)).map_err(|e| format!("无法打开剪贴板：{e}"))?;
        struct Clipboard;
        impl Drop for Clipboard {
            /// 离开作用域时关闭剪贴板，保证任何提前返回都不会留下锁定状态。
            fn drop(&mut self) {
                unsafe {
                    let _ = CloseClipboard();
                }
            }
        }
        let _clipboard = Clipboard;
        let block = GlobalAlloc(GMEM_MOVEABLE, data.len() * 2).map_err(|e| e.to_string())?;
        let ptr = GlobalLock(block);
        if ptr.is_null() {
            let _ = GlobalFree(Some(block));
            return Err("剪贴板内存锁定失败".into());
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), ptr.cast(), data.len());
        let _ = GlobalUnlock(block);
        if let Err(e) =
            EmptyClipboard().and_then(|_| SetClipboardData(13, Some(HANDLE(block.0))).map(|_| ()))
        {
            let _ = GlobalFree(Some(block));
            return Err(format!("复制失败：{e}"));
        }
    }
    Ok(())
}
/// 用系统默认浏览器打开一个**白名单内**的链接。
///
/// 参数：`url` 必须与下方 `ALLOWED` 中的某一项完全相等，其余一律拒绝。
/// 返回：成功为 `Ok`；不在白名单或 `ShellExecuteW` 失败时返回中文错误文本。
/// 副作用：会启动外部浏览器。
/// 注意：这是安全边界，白名单不得放宽；URL 来自界面文本，绝不能直接交给 shell。
pub fn open_link(url: &str) -> Result<(), String> {
    // Links are an explicit allowlist; UI text is never passed to a shell command.
    const ALLOWED: &[&str] = &[
        "https://pawnio.eu",
        "https://slint.dev",
        "https://github.com/Natsuki-Hui/nano-stat",
        "https://github.com/Natsuki-Hui/nano-stat/releases",
        "https://github.com/Natsuki-Hui/nano-stat/issues",
    ];
    if !ALLOWED.contains(&url) {
        return Err("链接不在既有界面允许范围内".into());
    }
    let url: Vec<u16> = url.encode_utf16().chain(Some(0)).collect();
    let result = unsafe {
        windows::Win32::UI::Shell::ShellExecuteW(
            None,
            windows::core::w!("open"),
            windows::core::PCWSTR(url.as_ptr()),
            None,
            None,
            windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
        )
    };
    if result.0 as isize <= 32 {
        Err("无法打开默认浏览器".into())
    } else {
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    /// 创建本测试独占目录：进程号 + 自增序号 + 纳秒时间戳，create_dir 拒绝复用已有目录。
    fn directory() -> PathBuf {
        static SEQUENCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "nanostat-native-theme-{}-{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
        ));
        std::fs::create_dir(&path).unwrap();
        path
    }
    /// 仅成功且 DWORD 长度正确时解释值：0 为深色，非零为浅色。
    #[test]
    fn valid_system_theme_query_respects_value() {
        let bytes = std::mem::size_of::<u32>() as u32;
        assert!(system_dark_from_query(0, bytes, 0));
        assert!(!system_dark_from_query(0, bytes, 1));
        assert!(!system_dark_from_query(0, bytes, u32::MAX));
    }
    /// 失败时不使用可能未写入或已清零的缓冲区；不访问实际注册表。
    #[test]
    fn failed_system_theme_query_defaults_to_dark() {
        let bytes = std::mem::size_of::<u32>() as u32;
        for status in [2, 5, 234, u32::MAX] {
            for value in [0, 1, u32::MAX] {
                assert!(system_dark_from_query(status, bytes, value));
            }
        }
    }
    /// 即使 API 返回成功，截断、空值或超长结果也必须默认深色。
    #[test]
    fn malformed_system_theme_query_length_defaults_to_dark() {
        for bytes in [0, 1, 2, 3, 5, 8, u32::MAX] {
            for value in [0, 1, u32::MAX] {
                assert!(system_dark_from_query(0, bytes, value));
            }
        }
    }
    /// 越界的主题模式必须被拒绝，不能悄悄落到某个默认值。
    #[test]
    fn bad_mode_is_rejected() {
        let mut s = ThemeStore::open(Path::new("Z:\\unused-native-ui-test"));
        assert!(s.change(5).is_err());
    }
    /// 回归锁：非白名单链接（含 `javascript:` 伪协议与相似域名）必须被拒绝。
    #[test]
    fn links_are_allowlisted() {
        assert!(open_link("javascript:alert(1)").is_err());
        assert!(open_link("https://github.com/Natsuki-Hui/nano-stat.invalid").is_err());
    }
    /// 三种主题模式往返持久化；非法值必须回退为深色（0）。
    #[test]
    fn all_theme_modes_round_trip_and_invalid_falls_back_to_dark() {
        let path = directory();
        let mut s = ThemeStore::open(&path);
        assert_eq!(s.mode, 0);
        for mode in [0, 1, 2, 0] {
            s.change(mode).unwrap();
            assert_eq!(ThemeStore::open(&path).mode, mode);
        }
        std::fs::write(path.join("ui-preferences.json"), "{\"theme\":\"bad\"}").unwrap();
        assert_eq!(ThemeStore::open(&path).mode, 0);
        std::fs::remove_file(path.join("ui-preferences.json")).unwrap();
        std::fs::remove_dir(&path).unwrap();
    }
    /// 保存失败时错误必须可见，且绝不能覆盖掉那个挡住写入的文件。
    #[test]
    fn preference_failure_is_visible_and_never_overwrites_blocker() {
        let path = directory();
        let blocker = path.join("blocker");
        std::fs::write(&blocker, "owned").unwrap();
        let mut s = ThemeStore::open(&blocker);
        assert!(s.change(1).unwrap_err().contains("仅本次生效"));
        assert_eq!(s.mode, 1);
        assert_eq!(std::fs::read_to_string(&blocker).unwrap(), "owned");
        std::fs::remove_file(&blocker).unwrap();
        std::fs::remove_dir(&path).unwrap();
    }
}
