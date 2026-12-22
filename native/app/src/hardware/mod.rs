//! 硬件采集与前后端数据契约：游戏指标只在前台游戏场景输出。
pub mod api_detect;
pub mod cpu;
pub mod disk;
pub mod display;
pub mod fps;
mod frame_stats;
pub mod game;
pub mod gpu;
pub mod lhm;
pub mod memory;
pub mod network;
pub mod presentmon;
mod presentmon_data;
pub mod types;

use once_cell::sync::Lazy;
use std::sync::Mutex;
use std::time::Instant;
use sysinfo::{CpuRefreshKind, MemoryRefreshKind, RefreshKind, System};
use types::*;

/// 只刷新 CPU 与内存：硬件采集不读取进程列表，避免启动时枚举所有进程并长期保留。
pub fn system_refresh_kind() -> RefreshKind {
    RefreshKind::new()
        .with_cpu(CpuRefreshKind::everything())
        .with_memory(MemoryRefreshKind::everything())
}

/// 共享系统实例，连续刷新 CPU 与内存使用率。
pub static SYSTEM: Lazy<Mutex<System>> = Lazy::new(|| {
    Mutex::new(System::new_with_specifics(system_refresh_kind()))
});
/// 从应用初始化记录单调时钟，运行时长不受调整系统时间影响。
static RUN_STARTED: Lazy<Instant> = Lazy::new(Instant::now);

/// 应用启动时初始化监控运行计时。
pub fn start_runtime_clock() {
    Lazy::force(&RUN_STARTED);
}

/// 获取硬件概览。
pub fn get_hardware_overview() -> HardwareOverview {
    let mut sys = SYSTEM.lock().unwrap_or_else(|p| p.into_inner());
    sys.refresh_specifics(system_refresh_kind());
    HardwareOverview {
        cpu: cpu::get_cpu_info(&sys),
        gpu: gpu::get_gpu_info(),
        memory: memory::get_memory_info(&sys),
        disks: disk::get_disk_info(&sys),
        network: network::get_network_info(&sys),
        display: display::get_display_info(),
    }
}

/// 游戏场景输出目标 PID 的 Present 与显示帧统计；FG 类型只取同 PID 的实测标签。
pub fn get_realtime_stats() -> RealtimeStats {
    let mut sys = SYSTEM.lock().unwrap_or_else(|p| p.into_inner());
    // bridge 在运行期自行重启（崩溃 / 启动顺序）；资源根已由采集器启动时确定。
    // 温度来自 lhm-bridge 子进程（不在 RealtimeStats 里）；采集器负责它在运行期的重启。
    sys.refresh_cpu_usage();
    sys.refresh_memory();
    let foreground = game::foreground_snapshot();
    let foreground_pid = foreground.pid;
    let mut is_game_active = foreground.is_game_active;
    // 只有窗口本身覆盖整屏且未最大化的全屏游戏才允许贴靠顶部；
    // 后续 ETW 识别出的窗口化游戏/软件仍可显示 OSD，但只按非贴边悬浮摆位。
    let fullscreen_game = foreground.fullscreen_game;
    // 仍为前台应用设置目标，诊断可观察应用渲染；非游戏数据不进入 OSD 契约。
    fps::set_target_pid(foreground_pid);
    fps::settle_fps();
    let fg_probe = if foreground_pid.is_some() && (is_game_active || foreground.api_candidate) {
        Some(api_detect::probe(foreground_pid))
    } else {
        None
    };
    // 窗口化游戏不满足全屏覆盖率时：只要 ETW 观察到该前台进程真实的渲染/Present
    // 活动，并识别出 D3D9/D3D11/D3D12/Vulkan/DXGI 等渲染模式，就按游戏场景激活，
    // 让 OSD 跟随其窗口而不是只在全屏时出现。
    if !is_game_active {
        if let Some(probe) = fg_probe {
            if probe.runtime_active && api_detect::is_render_mode(probe.api) {
                is_game_active = true;
            }
        }
    }
    // 只为游戏目标启动外部显示采集，切到桌面即取消并清空旧代际。
    presentmon::set_target_pid(if is_game_active { foreground_pid } else { None });
    let displayed = presentmon::snapshot();
    let raw_snapshot = if is_game_active {
        Some(fps::raw_snapshot())
    } else {
        None
    };
    lhm::ensure_alive();
    let lhm = lhm::telemetry();
    let gpu_realtime = gpu::get_realtime();
    let gpu_temp = lhm.gpu_temp.or(gpu_realtime.temperature);
    let disk_rates = disk::get_disk_rates();
    let memory_info = memory::get_memory_info(&sys);
    let fps_raw = raw_snapshot.and_then(|raw| raw.0);
    let fps_display = if is_game_active { displayed.fps } else { None };
    let mut stats = RealtimeStats {
        cpu_usage: cpu::get_cpu_usage(&sys),
        cpu_temp: cpu::get_cpu_temperature_with(lhm.cpu_temp),
        cpu_frequency: cpu::get_cpu_frequency(&sys),
        cpu_power: lhm.cpu_power,
        gpu_usage: gpu_realtime.usage,
        gpu_temp,
        gpu_clock: gpu_realtime.core_clock,
        gpu_power: gpu_realtime.power_usage,
        igpu_power: lhm.igpu_power,
        vram_used: gpu_realtime.vram_used,
        vram_total: gpu_realtime.vram_total,
        memory_usage: memory::get_memory_usage(&sys),
        memory_used: memory_info.used,
        memory_total: memory_info.total,
        network_stats: network::get_network_stats(&sys),
        disk_read_rate: disk_rates.map(|(read, _)| read),
        disk_write_rate: disk_rates.map(|(_, write)| write),
        is_game_active,
        fullscreen_game,
        desktop_active: foreground.desktop_active,
        foreground_pid: if !is_game_active && !foreground.desktop_active {
            foreground_pid
        } else {
            None
        },
        game_pid: if is_game_active { foreground_pid } else { None },
        fps: fps_display.or(fps_raw),
        fps_raw,
        raw_frame_source: if is_game_active {
            Some("pid-present".into())
        } else {
            None
        },
        fps_display,
        fps_1pct: raw_snapshot.and_then(|raw| raw.1),
        fps_01pct: raw_snapshot.and_then(|raw| raw.2),
        frame_time: raw_snapshot.and_then(|raw| raw.3),
        fps_display_1pct: if is_game_active {
            displayed.fps_1pct
        } else {
            None
        },
        fps_display_01pct: if is_game_active {
            displayed.fps_01pct
        } else {
            None
        },
        frame_time_display: if is_game_active {
            displayed.frame_time
        } else {
            None
        },
        display_source: if is_game_active {
            displayed.source.map(String::from)
        } else {
            None
        },
        display_status: displayed.status.into(),
        display_error: displayed.error.clone(),
        graphics_api: if is_game_active {
            fg_probe.and_then(|probe| probe.api).map(String::from)
        } else {
            None
        },
        fg_enabled: fg_probe.and_then(|probe| probe.enabled),
        fg_type: api_detect::select_fg_type(
            displayed.generated_type.filter(|_| {
                is_game_active
                    && foreground_pid.is_some_and(|pid| displayed.pid == Some(pid))
            }),
            fg_probe.and_then(|probe| probe.signal),
        ),
        run_time_seconds: RUN_STARTED.elapsed().as_secs(),
        timestamp: chrono::Utc::now().timestamp_millis(),
    };
    if (!foreground.still_current() && !game::still_foreground(&foreground))
        || (foreground.desktop_active && !game::is_desktop_foreground())
    {
        // 采集间隙切换前台，整组游戏字段作废；硬件指标仍可使用。
        // 只有"前台确实换成了别的窗口"才作废：采集往返期间读到的仍是同一个窗口，
        // 哪怕它片刻被对话框盖住，这一次的渲染模式/帧率也照样成立，不再闪空。
        // 桌面切到同一 explorer.exe 进程下的文件资源管理器窗口时 PID 不变，
        // 必须单独复核桌面窗口类，避免普通软件前台仍保留桌面 OSD。
        stats.is_game_active = false;
        stats.fullscreen_game = false;
        stats.desktop_active = false;
        stats.foreground_pid = None;
        stats.game_pid = None;
        stats.fps = None;
        stats.fps_raw = None;
        stats.raw_frame_source = None;
        stats.fps_1pct = None;
        stats.fps_01pct = None;
        stats.frame_time = None;
        stats.fps_display = None;
        stats.fps_display_1pct = None;
        stats.fps_display_01pct = None;
        stats.frame_time_display = None;
        stats.display_source = None;
        stats.graphics_api = None;
        stats.fg_enabled = None;
        stats.fg_type = None;
    }
    stats
}
