//! 前台游戏窗口几何探测（平台层）。
//!
//! 只负责把给定 PID 映射为“最值得贴住的顶层窗口客户区矩形”，不持有 OSD 渲染状态。
//! 依赖方向：`window_probe -> osd_model`；策略层与 OSD 后端都只消费这里的返回值。

use crate::osd_model::Anchor;

#[cfg(windows)]
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, POINT, RECT};
#[cfg(windows)]
use windows::Win32::Graphics::Gdi::ClientToScreen;
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClientRect, GetWindow, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
    IsWindowVisible, GW_OWNER,
};

/// 找出某个进程最值得贴住的顶层窗口，返回它的**客户区**屏幕矩形。
///
/// 只接受可见、无属主（`GW_OWNER` 为空，排除对话框和工具窗）、有标题的顶层窗口，
/// 然后取客户区面积最大的那个——游戏常见"启动器 + 游戏本体"两个窗口，大的通常是本体。
/// 客户区而非窗口矩形，是为了让面板贴着游戏画面，而不是压在标题栏上。
pub fn window_client_rect(pid: u32) -> Option<Anchor> {
    #[cfg(windows)]
    {
        struct Search {
            pid: u32,
            best: Option<(i64, Anchor)>,
        }
        unsafe extern "system" fn callback(hwnd: HWND, data: LPARAM) -> BOOL {
            let search = &mut *(data.0 as *mut Search);
            let mut owner = 0u32;
            let _ = GetWindowThreadProcessId(hwnd, Some(&mut owner));
            if owner != search.pid
                || !IsWindowVisible(hwnd).as_bool()
                || IsIconic(hwnd).as_bool()
                || !GetWindow(hwnd, GW_OWNER).unwrap_or_default().0.is_null()
            {
                return BOOL(1);
            }
            let mut title = [0u16; 2];
            if GetWindowTextW(hwnd, &mut title) == 0 {
                return BOOL(1);
            }
            let mut client = RECT::default();
            if GetClientRect(hwnd, &mut client).is_err() {
                return BOOL(1);
            }
            let width = i64::from(client.right - client.left);
            let height = i64::from(client.bottom - client.top);
            if width <= 0 || height <= 0 {
                return BOOL(1);
            }
            let mut origin = POINT { x: 0, y: 0 };
            if !ClientToScreen(hwnd, &mut origin).as_bool() {
                return BOOL(1);
            }
            let area = width * height;
            if search.best.as_ref().is_none_or(|(best, _)| area > *best) {
                search.best = Some((
                    area,
                    Anchor {
                        left: origin.x,
                        top: origin.y,
                        right: origin.x + width as i32,
                        bottom: origin.y + height as i32,
                    },
                ));
            }
            BOOL(1)
        }
        let mut search = Search { pid, best: None };
        let ok = unsafe {
            EnumWindows(
                Some(callback),
                LPARAM(&mut search as *mut Search as isize),
            )
        };
        ok.ok().and(search.best).map(|(_, anchor)| anchor)
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        None
    }
}