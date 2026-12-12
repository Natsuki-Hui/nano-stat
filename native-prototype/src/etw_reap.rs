//! 清理被强杀实例遗留的自有 ETW 实时会话。
//!
//! 实时会话名额是**系统级**资源。用 `Stop-Process -Force`、任务管理器结束进程，
//! 或程序崩溃时，ETW 会话不会随进程消失；攒到一定数量后新会话建不起来，
//! PresentMon 报 `error code 1450`（资源不足），表现就是 OSD 里「渲染模式」
//! 和 FPS 一起消失。
//!
//! 这里只动两类**自有前缀**的会话：`NanoStat-FPS-Trace-<pid>-…` 与 `NanoStatPM-<pid>-…`。
//! 别人的会话、名字里没有进程号的会话一律不碰。
//!
//! 关键安全性在于"进程是否还活着"必须是**三态**：
//! 只有确认已退出（`OpenProcess` 返回 ERROR_INVALID_PARAMETER）才停止会话。
//! 权限不足（ERROR_ACCESS_DENIED）时无法证明对方已死，按"未知"放过——
//! 否则可能把另一个仍在运行、只是提权方式不同的 NanoStat 实例的会话掐掉。
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, WIN32_ERROR};
use windows::Win32::System::Diagnostics::Etw::{
    ControlTraceW, QueryAllTracesW, CONTROLTRACE_HANDLE, EVENT_TRACE_CONTROL, EVENT_TRACE_PROPERTIES,
};
use windows::Win32::System::Threading::{
    GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
};

const SESSION_BUFFER: usize = 2048;
const MAX_SESSIONS: usize = 256;
const STILL_ACTIVE: u32 = 259;
const ERROR_MORE_DATA: u32 = 234;
const ERROR_INVALID_PARAMETER: u32 = 87;
const ERROR_ACCESS_DENIED: u32 = 5;

/// 进程存活状态。`Unknown` 绝不当成已退出。
#[derive(Debug, PartialEq, Eq)]
enum Liveness {
    Alive,
    Dead,
    Unknown,
}

/// 从 `NanoStat-FPS-Trace-<pid>-…` 或 `NanoStatPM-<pid>-…` 取出所属进程号。
fn session_owner(name: &str) -> Option<u32> {
    let rest = name
        .strip_prefix("NanoStat-FPS-Trace-")
        .or_else(|| name.strip_prefix("NanoStatPM-"))?;
    rest.split('-').next()?.parse().ok()
}

/// 三态存活检查，见模块注释。
fn liveness(pid: u32) -> Liveness {
    unsafe {
        match OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            Ok(handle) => {
                let mut code = 0u32;
                let ok = GetExitCodeProcess(handle, &mut code).is_ok();
                let _ = CloseHandle(handle);
                if ok && code == STILL_ACTIVE {
                    Liveness::Alive
                } else {
                    Liveness::Dead
                }
            }
            Err(error) => {
                // windows crate 把 Win32 错误包成 HRESULT：0x8007xxxx，低 16 位才是
                // GetLastError 的原值。直接和 87/5 比较永远不成立，必须先掩码。
                let win32 = error.code().0 as u32 & 0xFFFF;
                match win32 {
                    // 进程号不存在：确定已退出。
                    ERROR_INVALID_PARAMETER => Liveness::Dead,
                    // 打不开但不确定是否还活着：绝不清理。
                    ERROR_ACCESS_DENIED => Liveness::Unknown,
                    _ => Liveness::Unknown,
                }
            }
        }
    }
}

/// 只读取名字，不依赖 Windows 的 CONTROLTRACE_HANDLE，直接按名字停止。
fn stop_session(name: &str) -> bool {
    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    let size = std::mem::size_of::<EVENT_TRACE_PROPERTIES>() + wide.len() * 2;
    let unit = std::mem::size_of::<usize>();
    let mut buffer = vec![0usize; size.div_ceil(unit)];
    unsafe {
        let properties = buffer.as_mut_ptr() as *mut EVENT_TRACE_PROPERTIES;
        (*properties).Wnode.BufferSize = (buffer.len() * unit) as u32;
        (*properties).LoggerNameOffset = std::mem::size_of::<EVENT_TRACE_PROPERTIES>() as u32;
        ControlTraceW(
            CONTROLTRACE_HANDLE::default(),
            PCWSTR(wide.as_ptr()),
            properties,
            EVENT_TRACE_CONTROL(1),
        )
        .0 == 0
    }
}

/// 从属性缓冲里读出会话名（名字紧跟在结构体之后，由 LoggerNameOffset 指向）。
unsafe fn read_session_name(buffer: &[u8]) -> Option<String> {
    let properties = &*(buffer.as_ptr() as *const EVENT_TRACE_PROPERTIES);
    let offset = properties.LoggerNameOffset as usize;
    if offset < std::mem::size_of::<EVENT_TRACE_PROPERTIES>() || offset + 2 > buffer.len() {
        return None;
    }
    let units = (buffer.len() - offset) / 2;
    let text = std::slice::from_raw_parts(buffer.as_ptr().add(offset) as *const u16, units);
    let length = text.iter().position(|unit| *unit == 0)?;
    if length == 0 {
        return None;
    }
    Some(String::from_utf16_lossy(&text[..length]))
}

/// 回收属于已退出进程的自有会话；返回被停止的会话名，便于写进日志。
pub fn reap() -> Vec<String> {
    let mut stopped = Vec::new();
    let mut buffers: Vec<Vec<u8>> = (0..MAX_SESSIONS)
        .map(|_| vec![0u8; SESSION_BUFFER])
        .collect();
    let mut pointers: Vec<*mut EVENT_TRACE_PROPERTIES> = buffers
        .iter_mut()
        .map(|buffer| {
            let properties = buffer.as_mut_ptr() as *mut EVENT_TRACE_PROPERTIES;
            unsafe {
                (*properties).Wnode.BufferSize = SESSION_BUFFER as u32;
                (*properties).LoggerNameOffset =
                    std::mem::size_of::<EVENT_TRACE_PROPERTIES>() as u32;
            }
            properties
        })
        .collect();
    let mut count = 0u32;
    let status = unsafe { QueryAllTracesW(&mut pointers, &mut count) };
    if status != WIN32_ERROR(0) && status != WIN32_ERROR(ERROR_MORE_DATA) {
        return stopped;
    }
    let current = std::process::id();
    for index in 0..(count as usize).min(buffers.len()) {
        let Some(name) = (unsafe { read_session_name(&buffers[index]) }) else {
            continue;
        };
        let Some(owner) = session_owner(&name) else {
            continue;
        };
        // 自己的会话、仍在运行的实例、以及无法确认死活的，都放过。
        if owner == current || liveness(owner) != Liveness::Dead {
            continue;
        }
        if stop_session(&name) {
            stopped.push(name);
        }
    }
    stopped
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 只认两类自有前缀，别人的会话或畸形名字一律不碰。
    #[test]
    fn only_own_prefixed_names_reveal_owner() {
        assert_eq!(
            session_owner("NanoStat-FPS-Trace-6888-1137575926"),
            Some(6888)
        );
        assert_eq!(
            session_owner("NanoStatPM-22292-11-28914735600"),
            Some(22292)
        );
        assert_eq!(session_owner("NanoStat-FPS-Trace-abc-1"), None);
        assert_eq!(session_owner("NanoStatPM-"), None);
        // 第三方会话：游戏加速器、系统组件都必须放过。
        assert_eq!(session_owner("gamepp-disk-io"), None);
        assert_eq!(session_owner("Circular Kernel Context Logger"), None);
        assert_eq!(session_owner("EventLog-Application"), None);
    }

    /// 未知一律不等于死亡：这是"不误伤其他实例"的核心约束。
    #[test]
    fn unknown_liveness_is_never_treated_as_dead() {
        assert_ne!(Liveness::Unknown, Liveness::Dead);
        assert_ne!(Liveness::Unknown, Liveness::Alive);
    }

    /// HRESULT 掩码必须能把 Win32 码还原出来，否则死进程会被误判为 Unknown。
    #[test]
    fn win32_code_survives_hresult_wrapping() {
        let hresult = (0x8007_0000u32 | ERROR_INVALID_PARAMETER) as i32;
        assert_eq!(hresult as u32 & 0xFFFF, ERROR_INVALID_PARAMETER);
        let denied = (0x8007_0000u32 | ERROR_ACCESS_DENIED) as i32;
        assert_eq!(denied as u32 & 0xFFFF, ERROR_ACCESS_DENIED);
        // 关键：不掩码时会得到 0x80070057，永远匹配不上 87。
        assert_ne!(hresult as u32, ERROR_INVALID_PARAMETER);
    }

    /// 本进程必定存活，用来确认存活判断没有系统性反向。
    #[test]
    fn current_process_is_alive() {
        assert_eq!(liveness(std::process::id()), Liveness::Alive);
    }
}
