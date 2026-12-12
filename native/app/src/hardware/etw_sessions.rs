//! 回收被强杀进程留下的自有 ETW 实时会话。
//! 实时会话名额是系统级的，泄漏会让新的采集无法建立；这里只清理名字里带进程号、
//! 且该进程已经不存在或号被复用的会话，绝不接管仍在运行的其他实例或工具。
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, WIN32_ERROR};
use windows::Win32::System::Diagnostics::Etw::{
    ControlTraceW, QueryAllTracesW, CONTROLTRACE_HANDLE, EVENT_TRACE_CONTROL,
    EVENT_TRACE_PROPERTIES,
};
use windows::Win32::System::Threading::{
    GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
};

/// 会话名缓冲；两类自建名字都远短于此。
const SESSION_BUFFER: usize = 2048;
/// 一次最多检查的会话数，够覆盖正常桌面且不无界分配。
const MAX_SESSIONS: usize = 128;
const STILL_ACTIVE: u32 = 259;
/// 会话数超过数组长度时 QueryAllTracesW 返回它，已填好的部分仍然有效。
const ERROR_MORE_DATA: u32 = 234;

/// 从 `NanoStat-FPS-Trace-<pid>-…` 或 `NanoStatPM-<pid>-…` 取出所属进程号。
fn session_owner(name: &str) -> Option<u32> {
    let rest = name
        .strip_prefix("NanoStat-FPS-Trace-")
        .or_else(|| name.strip_prefix("NanoStatPM-"))?;
    rest.split('-').next()?.parse().ok()
}

/// 进程是否仍在运行；打不开句柄按已退出处理，宁可清理也不留泄漏。
fn process_alive(pid: u32) -> bool {
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
        let mut code = 0u32;
        let alive = GetExitCodeProcess(handle, &mut code).is_ok() && code == STILL_ACTIVE;
        let _ = CloseHandle(handle);
        alive
    }
}

/// 停止指定会话；成功返回 true。名字不存在时系统报错，按未停止处理。
fn stop_session(name: &str) -> bool {
    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    let size = std::mem::size_of::<EVENT_TRACE_PROPERTIES>() + wide.len() * 2;
    let unit = std::mem::size_of::<usize>();
    let mut buffer = vec![0usize; (size + unit - 1) / unit];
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

/// 会话名放在属性结构之后，由 LoggerNameOffset 指向的 UTF-16 串。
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

/// 枚举实时会话，停止属于已退出 NanoStat 进程的残留；返回被停止的会话名。
pub fn reap_orphaned_sessions() -> Vec<String> {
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
        if owner == current || process_alive(owner) {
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

    /// 只认两类自建前缀；别人的会话、畸形名字一律不碰。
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
        assert_eq!(session_owner("ManualPM-test-1"), None);
        assert_eq!(session_owner("gamepp-disk-io"), None);
        assert_eq!(session_owner("NanoStatPM-"), None);
    }
}
