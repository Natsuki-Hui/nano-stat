//! 仅正常采集模式回收已退出实例的、严格符合自有命名语法的 ETW 会话。
//!
//! 只认 `NanoStat-FPS-Trace-<pid>-<qpc>` / `NanoStatPM-<pid>-<epoch>-<qpc>`。
//! 数字必须为规范 ASCII 十进制；歧义名字、当前 PID、活进程和未知状态一律保留。
//! 名字不是密码学所有权证明：不扩大到同前缀任意名字，也不清理第三方会话。
//! `OpenProcess` 确认 PID 不存在或成功读到非 STILL_ACTIVE 退出码才判 Dead；
//! 任何查询失败都不能冒充退出。枚举/停止失败及部分结果必须交给调用方报告。

#[cfg(not(test))]
use windows::core::PCWSTR;
#[cfg(not(test))]
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::Etw::EVENT_TRACE_PROPERTIES;
#[cfg(not(test))]
use windows::Win32::System::Diagnostics::Etw::{
    ControlTraceW, QueryAllTracesW, CONTROLTRACE_HANDLE, EVENT_TRACE_CONTROL_STOP,
};
#[cfg(not(test))]
use windows::Win32::System::Threading::{
    GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
};

#[cfg(not(test))]
const MAX_SESSIONS: usize = 256;
// 两段分别容纳最大 1024 字符的会话名/文件名，并额外保留终止符。
const NAME_UNITS: usize = 1025;
const STILL_ACTIVE: u32 = 259;
const ERROR_MORE_DATA: u32 = 234;
const ERROR_INVALID_PARAMETER: u32 = 87;

/// 成功停止与未确认情况分开返回；空 stopped 绝不意味着“没有残留”。
#[derive(Debug, Default)]
pub struct ReapReport {
    pub stopped: Vec<String>,
    pub notices: Vec<String>,
}

#[derive(Debug, PartialEq, Eq)]
enum Liveness {
    Alive,
    Dead,
    Unknown(String),
}

/// 同时保证 EVENT_TRACE_PROPERTIES 和 UTF-16 的对齐，不把 Vec<u8>/usize 当结构体。
/// repr(C) 保证 properties 位于开头；偏移通过实际布局计算，不假设无填充。
#[repr(C)]
struct TraceBuffer {
    properties: EVENT_TRACE_PROPERTIES,
    names: [u16; NAME_UNITS * 2],
}

impl TraceBuffer {
    fn new() -> Self {
        let mut buffer = Self {
            properties: EVENT_TRACE_PROPERTIES::default(),
            names: [0; NAME_UNITS * 2],
        };
        buffer.properties.Wnode.BufferSize = std::mem::size_of::<Self>() as u32;
        buffer.properties.LoggerNameOffset = std::mem::offset_of!(Self, names) as u32;
        buffer.properties.LogFileNameOffset =
            (std::mem::offset_of!(Self, names) + NAME_UNITS * 2) as u32;
        buffer
    }

    fn as_properties_ptr(&mut self) -> *mut EVENT_TRACE_PROPERTIES {
        // 从整个缓冲派生指针，Windows 可写入 header 后的两个字符串区。
        (self as *mut Self).cast()
    }

    /// 不创建来自任意偏移的引用；所有长度/偏移先校验，再访问已有 u16 切片。
    fn session_name(&self) -> Result<String, &'static str> {
        let base = std::mem::offset_of!(Self, names);
        let size = self.properties.Wnode.BufferSize as usize;
        if size < base || size > std::mem::size_of::<Self>() {
            return Err("属性缓冲长度超出分配范围");
        }
        let relative = (self.properties.LoggerNameOffset as usize)
            .checked_sub(base)
            .ok_or("会话名偏移落入属性头")?;
        if relative % 2 != 0 {
            return Err("会话名偏移未按 UTF-16 对齐");
        }
        // 最远只读会话名区，不把后面的日志文件名误识别成会话名。
        let end = ((size - base) / 2).min(NAME_UNITS);
        let text = self.names.get(relative / 2..end).ok_or("会话名偏移越界")?;
        let length = text
            .iter()
            .position(|unit| *unit == 0)
            .ok_or("会话名缺少终止符")?;
        if length == 0 {
            return Err("会话名为空");
        }
        String::from_utf16(&text[..length]).map_err(|_| "会话名含无效 UTF-16")
    }
}

fn canonical_decimal(value: &str) -> Option<u64> {
    if value.is_empty()
        || (value.len() > 1 && value.starts_with('0'))
        || !value.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    value.parse().ok()
}

fn has_own_prefix(name: &str) -> bool {
    name.starts_with("NanoStat-FPS-Trace-") || name.starts_with("NanoStatPM-")
}

fn session_owner(name: &str) -> Option<u32> {
    let (rest, presentmon) = if let Some(rest) = name.strip_prefix("NanoStat-FPS-Trace-") {
        (rest, false)
    } else {
        (name.strip_prefix("NanoStatPM-")?, true)
    };
    let mut parts = rest.split('-');
    let pid = u32::try_from(canonical_decimal(parts.next()?)?).ok()?;
    // Idle/System/伪 PID 均不可能是本应用实例；尤其 PID 0 的 OpenProcess(87) 不是死亡证明。
    if matches!(pid, 0 | 4 | u32::MAX) {
        return None;
    }
    if presentmon {
        canonical_decimal(parts.next()?)?; // epoch 是 u64，允许初始值/回绕后的 0。
    }
    let qpc = canonical_decimal(parts.next()?)?;
    // 原命名来自正 i64 QPC；失败回落的 0 不足以提供无歧义实例标识，宁可保留。
    if qpc == 0 || qpc > i64::MAX as u64 || parts.next().is_some() {
        return None;
    }
    Some(pid)
}

fn exit_code_liveness(result: Result<u32, i32>) -> Liveness {
    match result {
        Ok(STILL_ACTIVE) => Liveness::Alive,
        Ok(_) => Liveness::Dead,
        Err(code) => Liveness::Unknown(format!(
            "GetExitCodeProcess 失败 (HRESULT 0x{:08X})",
            code as u32
        )),
    }
}

fn open_error_liveness(pid: u32, code: i32) -> Liveness {
    // 不能仅匹配低 16 位：非 Win32 facility 的 HRESULT 即使低位为 87 也不是 PID 不存在。
    if pid != 0 && code as u32 == (0x8007_0000 | ERROR_INVALID_PARAMETER) {
        Liveness::Dead
    } else {
        Liveness::Unknown(format!("OpenProcess 失败 (HRESULT 0x{:08X})", code as u32))
    }
}

#[cfg(not(test))]
fn liveness(pid: u32) -> Liveness {
    if pid == 0 {
        return Liveness::Unknown("拒绝查询歧义 PID 0".into());
    }
    unsafe {
        match OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            Ok(handle) => {
                let mut code = 0u32;
                let queried = GetExitCodeProcess(handle, &mut code)
                    .map(|()| code)
                    .map_err(|error| error.code().0);
                let closed = CloseHandle(handle);
                let result = exit_code_liveness(queried);
                if let Err(error) = closed {
                    return Liveness::Unknown(format!(
                        "{result:?}；CloseHandle 失败 (HRESULT 0x{:08X})",
                        error.code().0 as u32
                    ));
                }
                result
            }
            Err(error) => open_error_liveness(pid, error.code().0),
        }
    }
}

#[cfg(not(test))]
fn stop_session(name: &str) -> u32 {
    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    let mut buffer = TraceBuffer::new();
    unsafe {
        ControlTraceW(
            CONTROLTRACE_HANDLE::default(),
            PCWSTR(wide.as_ptr()),
            buffer.as_properties_ptr(),
            EVENT_TRACE_CONTROL_STOP,
        )
        .0
    }
}

/// 纯决策层：真实 Win32 调用仅在 reap 中注入，测试只能使用合成缓冲和假函数。
fn reap_returned(
    status: u32,
    count: u32,
    buffers: &[TraceBuffer],
    current_pid: u32,
    mut probe: impl FnMut(u32) -> Liveness,
    mut stop: impl FnMut(&str) -> u32,
) -> ReapReport {
    let mut report = ReapReport::default();
    if status != 0 && status != ERROR_MORE_DATA {
        report.notices.push(format!(
            "QueryAllTracesW 失败 (Win32 {status})，未执行回收；残留状态未知，不能视为无残留"
        ));
        return report;
    }
    let available = (count as usize).min(buffers.len());
    if status == ERROR_MORE_DATA || count as usize > buffers.len() {
        report.notices.push(format!(
            "QueryAllTracesW 结果不完整 (Win32 {status}，报告 {count} 个，可检查 {available} 个)；仅处理已返回项，不能确认全部残留"
        ));
    }
    for (index, buffer) in buffers.iter().take(available).enumerate() {
        let name = match buffer.session_name() {
            Ok(name) => name,
            Err(error) => {
                report.notices.push(format!(
                    "ETW 枚举第 {index} 项无法识别：{error}；已保留，残留状态未知"
                ));
                continue;
            }
        };
        let Some(owner) = session_owner(&name) else {
            if has_own_prefix(&name) {
                report.notices.push(format!(
                    "ETW 会话 {name} 不符合严格自有语法；所有权未知，已保留"
                ));
            }
            continue;
        };
        if owner == current_pid {
            continue;
        }
        match probe(owner) {
            Liveness::Alive => continue,
            Liveness::Unknown(reason) => {
                report.notices.push(format!(
                    "ETW 会话 {name} 的进程 {owner} 状态未知：{reason}；已保留"
                ));
                continue;
            }
            Liveness::Dead => {}
        }
        match stop(&name) {
            0 => report.stopped.push(name),
            ERROR_MORE_DATA => {
                // ControlTrace(STOP) 的 234 与 QueryAllTraces 不同：文档保证会话已经停止，
                // 只是输出统计缓冲不足；仍保留警告，不能静默吞掉部分结果。
                report.notices.push(format!(
                    "ControlTraceW 已停止 {name}，但返回统计不完整 (Win32 {ERROR_MORE_DATA})"
                ));
                report.stopped.push(name);
            }
            error => report.notices.push(format!(
                "ControlTraceW 停止 {name} 失败 (Win32 {error})；停止未确认，不能视为无残留"
            )),
        }
    }
    report
}

/// 仅处理当前权限可见的会话；不承诺覆盖不可见/私有会话，不自动重试或扩大所有权。
#[cfg(not(test))]
pub fn reap() -> ReapReport {
    let mut buffers: Vec<TraceBuffer> = (0..MAX_SESSIONS).map(|_| TraceBuffer::new()).collect();
    let mut pointers: Vec<*mut EVENT_TRACE_PROPERTIES> = buffers
        .iter_mut()
        .map(TraceBuffer::as_properties_ptr)
        .collect();
    let mut count = 0u32;
    let status = unsafe { QueryAllTracesW(&mut pointers, &mut count) };
    reap_returned(
        status.0,
        count,
        &buffers,
        std::process::id(),
        liveness,
        stop_session,
    )
}

/// 测试构建从编译期移除真实 QueryAllTraces/ControlTrace 路径，误调也不触碰系统 ETW。
#[cfg(test)]
pub fn reap() -> ReapReport {
    ReapReport {
        stopped: Vec::new(),
        notices: vec!["测试构建已禁用真实 ETW 残留回收".into()],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CURRENT: u32 = 6888;
    const OWN: &str = "NanoStat-FPS-Trace-22292-1137575926";
    const DENIED: i32 = 0x8007_0005u32 as i32;

    fn named(name: &str) -> TraceBuffer {
        let mut buffer = TraceBuffer::new();
        let wide: Vec<u16> = name.encode_utf16().collect();
        assert!(wide.len() < NAME_UNITS);
        buffer.names[..wide.len()].copy_from_slice(&wide);
        buffer
    }

    #[test]
    fn strict_names_match_actual_generators_and_reject_ambiguity() {
        assert_eq!(session_owner(OWN), Some(22292));
        assert_eq!(
            session_owner("NanoStatPM-22292-11-28914735600"),
            Some(22292)
        );
        assert_eq!(session_owner("NanoStatPM-22292-0-1"), Some(22292));
        for name in [
            "NanoStat-FPS-Trace-22292",
            "NanoStat-FPS-Trace-22292-",
            "NanoStatPM-22292-1",
            "NanoStat-FPS-Trace-0-1",
            "NanoStatPM-4-1-1",
            "NanoStatPM-4294967295-1-1",
            "NanoStatPM-4294967296-1-1",
            "NanoStatPM-022292-1-1",
            "NanoStatPM-+22292-1-1",
            "NanoStatPM-22292-01-1",
            "NanoStatPM-22292-1-01",
            "NanoStatPM-22292-1-0",
            "NanoStatPM-22292--1-1",
            "NanoStatPM-22292-1-1-extra",
            "NanoStatPM-22292-1-1-",
            "NanoStatPM-22292-18446744073709551616-1",
            "NanoStatPM-22292-1-9223372036854775808",
            "NanoStatPM-22292-1-１",
            "NanoStatPM-22292-1-1\0suffix",
            "NanoStatPM-22292-1-1 ",
            "nanostatpm-22292-1-1",
            "gamepp-disk-io",
            "Circular Kernel Context Logger",
            "EventLog-Application",
        ] {
            assert_eq!(session_owner(name), None, "must preserve {name:?}");
        }
    }

    #[test]
    fn failed_exit_code_query_is_unknown_and_never_invokes_stop() {
        for error in [DENIED, 0x8007_0057u32 as i32, 0x8000_4005u32 as i32] {
            assert!(matches!(
                exit_code_liveness(Err(error)),
                Liveness::Unknown(_)
            ));
            let report = reap_returned(
                0,
                1,
                &[named(OWN)],
                CURRENT,
                |_| exit_code_liveness(Err(error)),
                |_| panic!("unknown owner must not be stopped"),
            );
            assert!(report.stopped.is_empty());
            assert!(
                report
                    .notices
                    .iter()
                    .any(|notice| notice.contains("GetExitCodeProcess")
                        && notice.contains("状态未知"))
            );
        }
        assert_eq!(exit_code_liveness(Ok(STILL_ACTIVE)), Liveness::Alive);
        assert_eq!(exit_code_liveness(Ok(0)), Liveness::Dead);
        assert_eq!(exit_code_liveness(Ok(1)), Liveness::Dead);
    }

    #[test]
    fn only_exact_win32_invalid_parameter_for_nonzero_pid_proves_absence() {
        let invalid = 0x8007_0057u32 as i32;
        assert_eq!(open_error_liveness(22292, invalid), Liveness::Dead);
        for (pid, error) in [
            (0, invalid),
            (22292, DENIED),
            (22292, 0x8000_0057u32 as i32),
            (22292, 87),
        ] {
            assert!(matches!(
                open_error_liveness(pid, error),
                Liveness::Unknown(_)
            ));
        }
        let report = reap_returned(
            0,
            1,
            &[named(OWN)],
            CURRENT,
            |pid| open_error_liveness(pid, DENIED),
            |_| panic!("access denied must not stop"),
        );
        assert!(report.stopped.is_empty());
        assert!(report.notices[0].contains("OpenProcess"));
    }

    #[test]
    fn query_failure_is_reported_and_never_uses_even_populated_buffers() {
        let report = reap_returned(
            5,
            1,
            &[named(OWN)],
            CURRENT,
            |_| panic!("failed enumeration must not probe"),
            |_| panic!("must not stop"),
        );
        assert!(report.stopped.is_empty());
        assert!(report.notices[0].contains("QueryAllTracesW 失败 (Win32 5)"));
        assert!(report.notices[0].contains("不能视为无残留"));
    }

    #[test]
    fn partial_and_inconsistent_counts_are_bounded_and_reported() {
        for (status, count) in [(ERROR_MORE_DATA, 2), (0, u32::MAX)] {
            let mut stops = 0;
            let report = reap_returned(
                status,
                count,
                &[named(OWN)],
                CURRENT,
                |_| Liveness::Dead,
                |_| {
                    stops += 1;
                    0
                },
            );
            assert_eq!(stops, 1);
            assert_eq!(report.stopped, [OWN]);
            assert!(report.notices[0].contains("结果不完整"));
        }
        let report = reap_returned(
            ERROR_MORE_DATA,
            0,
            &[],
            CURRENT,
            |_| panic!("no entries"),
            |_| panic!("no entries"),
        );
        assert!(report.stopped.is_empty());
        assert!(report.notices[0].contains("不能确认全部残留"));
    }

    #[test]
    fn control_failure_and_partial_statistics_are_not_silently_lost() {
        for error in [5, 87, 4201, 7001] {
            let report = reap_returned(0, 1, &[named(OWN)], CURRENT, |_| Liveness::Dead, |_| error);
            assert!(report.stopped.is_empty());
            assert!(report.notices[0].contains(&format!("Win32 {error}")));
            assert!(report.notices[0].contains("停止未确认"));
        }
        let report = reap_returned(
            0,
            1,
            &[named(OWN)],
            CURRENT,
            |_| Liveness::Dead,
            |_| ERROR_MORE_DATA,
        );
        assert_eq!(report.stopped, [OWN]);
        assert!(report.notices[0].contains("统计不完整"));
    }

    #[test]
    fn current_alive_foreign_and_ambiguous_sessions_are_never_stopped() {
        let buffers = [
            named("NanoStat-FPS-Trace-6888-1"),
            named("EventLog-Application"),
            named("NanoStatPM-0-1-1"),
            named("NanoStatPM-22292-1-1-extra"),
            named(OWN),
        ];
        let mut probes = Vec::new();
        let report = reap_returned(
            0,
            buffers.len() as u32,
            &buffers,
            CURRENT,
            |pid| {
                probes.push(pid);
                Liveness::Alive
            },
            |_| panic!("must not stop"),
        );
        assert_eq!(probes, [22292]);
        assert!(report.stopped.is_empty());
        assert_eq!(report.notices.len(), 2);
    }

    #[test]
    fn buffers_are_aligned_and_offsets_cannot_escape_name_storage() {
        let mut buffer = named(OWN);
        assert_eq!(
            (buffer.as_properties_ptr() as usize) % std::mem::align_of::<EVENT_TRACE_PROPERTIES>(),
            0
        );
        assert_eq!(buffer.session_name().unwrap(), OWN);
        let base = std::mem::offset_of!(TraceBuffer, names) as u32;
        for offset in [
            0,
            base - 2,
            base + 1,
            base + (NAME_UNITS * 2) as u32,
            u32::MAX,
        ] {
            buffer.properties.LoggerNameOffset = offset;
            assert!(buffer.session_name().is_err(), "offset {offset}");
        }
        buffer.properties.LoggerNameOffset = base;
        for size in [0, base - 1, base, base + 1, u32::MAX] {
            buffer.properties.Wnode.BufferSize = size;
            assert!(buffer.session_name().is_err(), "size {size}");
        }
    }

    #[test]
    fn malformed_names_and_unterminated_buffers_are_reported_without_probe() {
        let mut unterminated = TraceBuffer::new();
        unterminated.names[..NAME_UNITS].fill(b'x' as u16);
        let mut invalid_utf16 = TraceBuffer::new();
        invalid_utf16.names[0] = 0xD800;
        let buffers = [unterminated, invalid_utf16, TraceBuffer::new()];
        let report = reap_returned(
            0,
            3,
            &buffers,
            CURRENT,
            |_| panic!("invalid name must not probe"),
            |_| panic!("invalid name must not stop"),
        );
        assert!(report.stopped.is_empty());
        assert_eq!(report.notices.len(), 3);
        assert!(report
            .notices
            .iter()
            .all(|notice| notice.contains("残留状态未知")));
    }

    #[test]
    fn test_build_cannot_run_real_etw_reaping() {
        let report = reap();
        assert!(report.stopped.is_empty());
        assert!(report.notices[0].contains("禁用真实 ETW"));
    }
}
