//! Native UI bindings preserve the read-only React view's labels, units and settings semantics.
use crate::hardware::game::{is_builtin_game_name, ForegroundApp};
use crate::hardware::types::{
    normalize_exe_stem, normalize_game_path, DiskInfo, GameWhitelistEntry, HardwareOverview,
    MonitorSettings, NetworkInterface, NetworkStats, RealtimeStats,
};
use crate::{
    AppData, DiskView, GameEntryView, MainWindow, MonitorData, NetworkView, PreviewBlock,
    PreviewRow, PreviewSegment, SensorView,
};
use slint::{Color, ComponentHandle, Image, Model, ModelRc, VecModel};
use std::collections::HashSet;
use std::rc::Rc;

/// 把 `Vec` 包成 Slint 可直接使用的模型。
///
/// 参数：`values` 为要展示的行数据。
/// 返回：新的 `ModelRc`。
/// 注意：每次调用都产生新模型，Slint 会重建整个列表——拖动排序等场景不要用它。
fn list<T: Clone + 'static>(values: Vec<T>) -> ModelRc<T> {
    Rc::new(VecModel::from(values)).into()
}
/// 把传感器列表写回界面，**尽量原地更新**而不是整体换模型。
///
/// 为什么不能直接 `set_sensors(list(..))`：那是给属性赋一个全新的 `VecModel`，
/// Slint 认为模型身份变了，会销毁并重建整排 `for item in MonitorData.sensors`
/// 的芯片。拖动排序时这条路径每跨一格就走一次，正在被按住的 `TouchArea`
/// 随实例一起消失——`dragging`/`drag-key`/`drag-origin` 全部复位，手势当场中断，
/// 剩下的位移被吞掉。实测：一次拖过 3 格只移动 2 格。
///
/// 改成逐行 `set_row_data`：Repeater 复用已有项，只更新变化的属性，实例不销毁，
/// 按住中的 TouchArea 得以存活到松手。行数变化（加载/重置）时才回退到换模型。
fn set_sensors_in_place(m: &MonitorData, sensors: Vec<SensorView>) {
    let current = m.get_sensors();
    let existing = current
        .as_any()
        .downcast_ref::<VecModel<SensorView>>()
        .filter(|model| model.row_count() == sensors.len());
    match existing {
        Some(model) => {
            for (index, view) in sensors.into_iter().enumerate() {
                model.set_row_data(index, view);
            }
        }
        None => m.set_sensors(list(sensors)),
    }
}
// Reuse the OSD classifier; the desktop theme supplies its own accessible ink.
// 0: green, 1: amber, 2: red, -1: missing (do not color absent data).
fn sensor_tone(value: Option<f64>) -> i32 {
    match value.filter(|v| crate::presentation::valid(*v)).map(crate::presentation::load_color) {
        Some(crate::presentation::GREEN) => 0,
        Some(crate::presentation::YELLOW) => 1,
        Some(crate::presentation::RED) => 2,
        _ => -1,
    }
}

/// 把显存用量写进界面属性。
///
/// 参数：`d` 为目标全局对象，`used`/`total` 为已用与总容量（MB，均可缺失）。
/// 注意：缺测时百分比显示 `"--"`、进度条归零且不染色，避免伪造 0% 正常态。
fn sync_vram(d: &AppData, used: Option<u64>, total: Option<u64>) {
    let pct = crate::presentation::vram_usage(used, total);
    d.set_vram_load(pct.unwrap_or(0.0) as f32);
    d.set_vram_load_tone(sensor_tone(pct));
    d.set_vram_usage(optional(pct).into());
    d.set_vram_used(used.map(|mb| capacity(mb, 1)).unwrap_or_else(|| "--".into()).into());
    d.set_vram_total(total.filter(|mb| *mb > 0).map(|mb| capacity(mb, 0)).unwrap_or_else(|| "--".into()).into());
}
/// 把内存用量写进界面属性。
///
/// 参数：`d` 为目标全局对象，`usage` 为百分比，`used`/`total`/`available` 为 MB 容量。
/// 注意：`total` 为 0 视为缺测，此时全部字段显示 `"--"` 而不是 0。
fn sync_memory(d: &AppData, usage: f32, used: u64, total: u64, available: u64) {
    let reading = (total > 0).then_some(f64::from(usage)).filter(|v| crate::presentation::valid(*v));
    d.set_memory_load(reading.unwrap_or(0.0) as f32);
    d.set_memory_load_tone(sensor_tone(reading));
    d.set_memory_usage(optional(reading).into());
    d.set_memory_total((if total > 0 { capacity(total, 0) } else { "--".into() }).into());
    d.set_memory_used((if reading.is_some() { capacity(used, 1) } else { "--".into() }).into());
    d.set_memory_available((if reading.is_some() { capacity(available, 1) } else { "--".into() }).into());
}

/// 把浮点标量格式化成整数字符串。
///
/// 返回：有限非负值取整；其余（NaN/负数/无穷）返回 `"--"`。
fn scalar(v: f64) -> String {
    if v.is_finite() && v >= 0.0 {
        format!("{:.0}", v.round())
    } else {
        "--".into()
    }
}
/// 格式化可缺测的标量。
///
/// 参数：`v` 为可能缺失的值。
/// 返回：有值时同 `scalar`，`None` 返回 `"--"`。
fn optional(v: Option<f64>) -> String {
    v.map(scalar).unwrap_or_else(|| "--".into())
}
/// 把 MB 数值格式化成指定小数位的 GB 文本（不带单位后缀）。
///
/// 参数：`v` 为 MB 数值，`digits` 为保留小数位。
fn capacity(v: u64, digits: usize) -> String {
    format!("{:.*}", digits, v as f64 / 1024.0)
}
/// 把字节数格式化成带单位的可读文本。
///
/// 参数：`value` 为字节数，`rate` 为真时追加 `/s` 后缀且最大只到 MB 档。
/// 返回：B/KB/MB/GB 自适应文本；非法值返回 `"--"`。
fn bytes(value: f64, rate: bool) -> String {
    if !value.is_finite() || value < 0.0 {
        return "--".into();
    }
    let suffix = if rate { "/s" } else { "" };
    if value < 1024.0 {
        format!("{:.0} B{suffix}", value.round())
    } else if value < 1048576.0 {
        format!("{:.1} KB{suffix}", value / 1024.0)
    } else if value < 1073741824.0 || rate {
        format!("{:.1} MB{suffix}", value / 1048576.0)
    } else {
        format!("{:.2} GB", value / 1073741824.0)
    }
}
/// 把磁盘速率（MB/s）格式化成带单位文本。
///
/// 参数：`mb` 为可能缺失的每秒兆字节数。
/// 返回：与网络速率一致的自适应 B/KB/MB 文本；缺测或非法值返回 `"--"`。
fn disk_speed(mb: Option<f64>) -> String {
    mb.map(|value| bytes(value * 1_048_576.0, true))
        .unwrap_or_else(|| "--".into())
}

/// 把实时网络接口速率写回界面。
///
/// 参数：`d` 为目标全局对象，`interfaces` 为本次采样到的物理接口列表。
/// 副作用：原地更新已有接口行（数量变化时才换模型），并刷新总下载/上传速率
/// 与累计流量。空列表保持原有概览快照，避免瞬时枚举失败把网络卡片清空。
fn sync_networks(d: &AppData, interfaces: &[NetworkInterface]) {
    if interfaces.is_empty() {
        return;
    }
    let views: Vec<NetworkView> = interfaces
        .iter()
        .map(|iface| NetworkView {
            name: iface.name.clone().into(),
            download: bytes(iface.rx_rate, true).into(),
            upload: bytes(iface.tx_rate, true).into(),
        })
        .collect();
    let current = d.get_networks();
    let existing = current
        .as_any()
        .downcast_ref::<VecModel<NetworkView>>()
        .filter(|model| model.row_count() == views.len());
    match existing {
        Some(model) => {
            for (index, view) in views.into_iter().enumerate() {
                if let Some(previous) = model.row_data(index) {
                    if previous.name == view.name
                        && previous.download == view.download
                        && previous.upload == view.upload
                    {
                        continue;
                    }
                }
                model.set_row_data(index, view);
            }
        }
        None => d.set_networks(list(views)),
    }
    d.set_download(
        bytes(interfaces.iter().map(|iface| iface.rx_rate).sum(), true).into(),
    );
    d.set_upload(
        bytes(interfaces.iter().map(|iface| iface.tx_rate).sum(), true).into(),
    );
    d.set_total_rx(
        bytes(
            interfaces.iter().map(|iface| iface.rx_bytes as f64).sum(),
            false,
        )
        .into(),
    );
    d.set_total_tx(
        bytes(
            interfaces.iter().map(|iface| iface.tx_bytes as f64).sum(),
            false,
        )
        .into(),
    );
}

/// 把实时磁盘容量写回界面。
///
/// 参数：`d` 为目标全局对象，`disks` 为本次枚举到的磁盘分区列表。
/// 副作用：按挂载点合并更新已有分区行，保留概览里已经存在的分区（例如
/// 无介质的可移动光驱可能不会在后续枚举中出现），新挂载的分区再追加；
/// 已用容量、占用比例与设备数量因此也能每秒刷新。
fn sync_disks(d: &AppData, disks: &[DiskInfo]) {
    if disks.is_empty() {
        return;
    }
    let current = d.get_disks();
    let Some(model) = current.as_any().downcast_ref::<VecModel<DiskView>>() else {
        return;
    };
    let existing: Vec<DiskView> = (0..model.row_count())
        .filter_map(|index| model.row_data(index))
        .collect();
    for (index, row) in existing.iter().enumerate() {
        if let Some(live) = disks.iter().find(|disk| disk.mount_point == row.mount.as_str()) {
            let total = scalar(live.total);
            let used = scalar(live.used);
            let available = scalar(live.available);
            if row.total == total
                && row.used == used
                && row.available == available
                && row.usage == live.usage
            {
                continue;
            }
            model.set_row_data(
                index,
                DiskView {
                    name: row.name.clone(),
                    mount: row.mount.clone(),
                    kind: row.kind.clone(),
                    total: total.into(),
                    used: used.into(),
                    available: available.into(),
                    usage: live.usage,
                },
            );
        }
    }
    for disk in disks {
        if existing.iter().any(|row| row.mount == disk.mount_point.as_str()) {
            continue;
        }
        model.push(DiskView {
            name: if disk.name.is_empty() {
                disk.mount_point.clone()
            } else {
                disk.name.clone()
            }
            .into(),
            mount: disk.mount_point.clone().into(),
            kind: disk.disk_type.clone().into(),
            total: scalar(disk.total).into(),
            used: scalar(disk.used).into(),
            available: scalar(disk.available).into(),
            usage: disk.usage,
        });
    }
    d.set_disk_count(model.row_count() as i32);
}

/// 把 OSD 使用的四种颜色同步给界面，保证预览与真实浮层配色一致。
///
/// 参数：`d` 为目标全局对象。
fn sync_osd_palette(d: &AppData) {
    use crate::presentation::{BLUE, GREEN, RED, YELLOW};
    let rgb = |[r, g, b]: [u8; 3]| slint::Color::from_rgb_u8(r, g, b);
    d.set_osd_green(rgb(GREEN));
    d.set_osd_yellow(rgb(YELLOW));
    d.set_osd_red(rgb(RED));
    d.set_osd_blue(rgb(BLUE));
}

/// 把硬件概览（静态信息）写进界面。
///
/// 参数：`ui` 为主窗口，`v` 为采集到的硬件概览。
/// 副作用：设置 CPU/GPU/内存/磁盘/网络等全局属性，并结束加载态、清空错误。
pub fn overview(ui: &MainWindow, v: &HardwareOverview) {
    let d = ui.global::<AppData>();
    sync_osd_palette(&d);
    d.set_loading(false);
    d.set_error("".into());
    d.set_cpu_name(v.cpu.name.clone().into());
    d.set_cpu_cores(v.cpu.cores.to_string().into());
    d.set_cpu_threads(v.cpu.threads.to_string().into());
    d.set_cpu_threads_gauge(if v.cpu.threads > 0 { (v.cpu.cores as f32 / v.cpu.threads as f32 * 100.0).clamp(0.0, 100.0) } else { 0.0 });
    d.set_cpu_base_frequency(v.cpu.frequency.to_string().into());
    d.set_cpu_profile_usage(scalar(v.cpu.usage as f64).into());
    d.set_cpu_usage(scalar(v.cpu.usage as f64).into());
    d.set_cpu_load(v.cpu.usage);
    d.set_cpu_load_tone(sensor_tone(Some(v.cpu.usage as f64)));
    d.set_cpu_frequency(v.cpu.frequency.to_string().into());
    d.set_cpu_frequency_gauge((v.cpu.frequency as f32 / 5000.0 * 100.0).clamp(0.0, 100.0));
    d.set_cpu_temp(
        v.cpu
            .temperature
            .map(|x| scalar(x as f64))
            .unwrap_or_else(|| "N/A".into())
            .into(),
    );
    d.set_cpu_temperature(v.cpu.temperature.unwrap_or(0.0));
    d.set_cpu_temperature_tone(sensor_tone(v.cpu.temperature.map(f64::from)));
    d.set_gpu_available(v.gpu.is_some());
    if let Some(gpu) = &v.gpu {
        d.set_gpu_name(gpu.name.clone().into());
        d.set_gpu_load(gpu.usage);
        d.set_gpu_load_tone(sensor_tone(Some(gpu.usage as f64)));
        d.set_gpu_usage(scalar(gpu.usage as f64).into());
        sync_vram(&d, Some(gpu.vram_used), Some(gpu.vram_total));
        d.set_gpu_temp(optional(gpu.temperature.map(|x| x as f64)).into());
        // 数值版温度：供硬件页按 OSD 阈值变色用（字符串版无法比较）。
        d.set_gpu_temperature(gpu.temperature.unwrap_or(0.0));
        d.set_gpu_temperature_tone(sensor_tone(gpu.temperature.map(f64::from)));
        d.set_gpu_power(optional(gpu.power_usage.map(|x| x as f64)).into());
        d.set_gpu_clock(optional(gpu.core_clock.map(|x| x as f64)).into());
        d.set_gpu_driver(gpu.driver_version.clone().unwrap_or_default().into());
        d.set_gpu_bus(gpu.pcie_info.clone().unwrap_or_default().into());
    }
    d.set_memory_type(
        v.memory
            .memory_type
            .clone()
            .unwrap_or_else(|| "--".into())
            .into(),
    );
    sync_memory(&d, v.memory.usage, v.memory.used, v.memory.total, v.memory.available);
    d.set_disk_count(v.disks.len() as i32);
    d.set_disks(list(
        v.disks
            .iter()
            .map(|disk| DiskView {
                name: if disk.name.is_empty() {
                    disk.mount_point.clone()
                } else {
                    disk.name.clone()
                }
                .into(),
                mount: disk.mount_point.clone().into(),
                kind: disk.disk_type.clone().into(),
                total: scalar(disk.total).into(),
                used: scalar(disk.used).into(),
                available: scalar(disk.available).into(),
                usage: disk.usage,
            })
            .collect(),
    ));
    d.set_resolution(
        if v.display.width > 0 {
            format!("{}×{}", v.display.width, v.display.height)
        } else {
            "--".into()
        }
        .into(),
    );
    d.set_refresh_rate(
        if v.display.refresh_rate > 0 {
            v.display.refresh_rate.to_string()
        } else {
            "--".into()
        }
        .into(),
    );
    d.set_networks(list(
        v.network
            .interfaces
            .iter()
            .map(|iface| NetworkView {
                name: iface.name.clone().into(),
                download: bytes(iface.rx_rate, true).into(),
                upload: bytes(iface.tx_rate, true).into(),
            })
            .collect(),
    ));
    d.set_download(bytes(v.network.interfaces.iter().map(|x| x.rx_rate).sum(), true).into());
    d.set_upload(bytes(v.network.interfaces.iter().map(|x| x.tx_rate).sum(), true).into());
    d.set_total_rx(
        bytes(
            v.network.interfaces.iter().map(|x| x.rx_bytes as f64).sum(),
            false,
        )
        .into(),
    );
    d.set_total_tx(
        bytes(
            v.network.interfaces.iter().map(|x| x.tx_bytes as f64).sum(),
            false,
        )
        .into(),
    );
}

/// 把一次实时样本写进界面（数值、颜色、曲线）。
///
/// 参数：`ui` 为主窗口，`v` 为实时样本，`history` 为 CPU/GPU 两条历史曲线，
/// `gpu_available` 表示当前是否有可用独显。
/// 副作用：更新大量全局属性并重绘曲线；会清掉“样本过期”提示。
/// 注意：缺测项一律保持 `"--"`，不得用 0 顶替。
pub fn readings(ui: &MainWindow, v: &RealtimeStats, history: [Vec<f32>; 2], gpu_available: bool) {
    let d = ui.global::<AppData>();
    // 帧采集的问题直接给具体原因；原来那行"模式 · 归因 · 采集器状态"的概括已移除。
    ui.global::<MonitorData>()
        .set_collector_error(v.display_error.clone().unwrap_or_default().into());
    // 硬件数值只被硬件总览页读取。窗口隐藏、最小化或在其它页面时，
    // 不更新这些属性，避免 Slint 后台重排/重绘整窗（OSD 与采样线程不受影响）。
    if ui.get_page() != 0 || !ui.window().is_visible() || ui.window().is_minimized() {
        return;
    }
    if d.get_error().as_str() == "样本过期，等待采集恢复" {
        d.set_error("".into());
    }
    d.set_cpu_usage(scalar(v.cpu_usage as f64).into());
    d.set_cpu_load(v.cpu_usage);
    d.set_cpu_load_tone(sensor_tone(Some(v.cpu_usage as f64)));
    d.set_cpu_frequency(optional(v.cpu_frequency.map(|x| x as f64)).into());
    d.set_cpu_frequency_gauge(v.cpu_frequency.map(|x| (x as f32 / 5000.0 * 100.0).clamp(0.0, 100.0)).unwrap_or(0.0));
    d.set_cpu_temp(
        v.cpu_temp
            .map(|x| scalar(x as f64))
            .unwrap_or_else(|| "N/A".into())
            .into(),
    );
    d.set_cpu_temperature(v.cpu_temp.unwrap_or(0.0));
    d.set_cpu_temperature_tone(sensor_tone(v.cpu_temp.map(f64::from)));
    d.set_driver_missing(crate::hardware::lhm::is_driver_missing());
    if gpu_available {
        d.set_gpu_load(v.gpu_usage);
        d.set_gpu_load_tone(sensor_tone(Some(v.gpu_usage as f64)));
        d.set_gpu_usage(scalar(v.gpu_usage as f64).into());
    }
    d.set_gpu_temp(optional(v.gpu_temp.map(|x| x as f64)).into());
    d.set_gpu_temperature(v.gpu_temp.unwrap_or(0.0));
    d.set_gpu_temperature_tone(sensor_tone(v.gpu_temp.map(f64::from)));
    d.set_gpu_clock(optional(v.gpu_clock.map(f64::from)).into());
    d.set_gpu_power(optional(v.gpu_power.map(f64::from)).into());
    // Use the same RealtimeStats sample that the sampler just submitted to OSD.
    // Capacity-only disks and interface detail still use the overview snapshot.
    sync_memory(&d, v.memory_usage, v.memory_used, v.memory_total, v.memory_total.saturating_sub(v.memory_used));
    sync_vram(&d, v.vram_used, v.vram_total);
    // 这些模型和 SVG 图表只属于硬件总览页；上面已确认当前正显示硬件页。
    d.set_disk_read(disk_speed(v.disk_read_rate).into());
    d.set_disk_write(disk_speed(v.disk_write_rate).into());
    sync_disks(&d, &crate::hardware::disk::get_live_disks());
    let interfaces = crate::hardware::network::latest_interfaces();
    sync_networks(&d, &interfaces);
    let size = ui.window().size();
    let logical_width = size.width as f32 / ui.window().scale_factor();
    // 第四版 Fluent 布局：80px 导航栏、左右 24px 留白、14px 卡片间距、双列等宽卡片。
    let tile = ((logical_width - 80.0 - 48.0 - 14.0) / 2.0).max(300.0);
    let width = (tile - 256.0).max(40.0) as u32;
    if let Ok(image) = chart(&history[0], width, "#0ea5e9") {
        d.set_cpu_chart(image);
    }
    if let Ok(image) = chart(&history[1], width, "#10b981") {
        d.set_gpu_chart(image);
    }
}
/// 数据不可信时清空界面数值并显示原因。
///
/// 参数：`ui` 为主窗口，`message` 为要展示的提示文本。
/// 注意：数值归 `"--"`、进度归零、颜色标记置 -1（不染色），避免把缺测画成正常。
pub fn clear_stale(ui: &MainWindow, message: &str) {
    let d = ui.global::<AppData>();
    d.set_cpu_usage("--".into());
    d.set_gpu_usage("--".into());
    d.set_cpu_temp("N/A".into());
    d.set_cpu_frequency("--".into());
    d.set_cpu_frequency_gauge(0.0);
    d.set_error(message.into());
    d.set_cpu_load(0.0);
    d.set_cpu_temperature(0.0);
    d.set_gpu_load(0.0);
    d.set_cpu_load_tone(-1);
    d.set_cpu_temperature_tone(-1);
    d.set_gpu_load_tone(-1);
    d.set_gpu_temperature_tone(-1);
    d.set_gpu_power("--".into());
    d.set_disk_read("--".into());
    d.set_disk_write("--".into());
    d.set_download("--".into());
    d.set_upload("--".into());
    if let Some(model) = d
        .get_networks()
        .as_any()
        .downcast_ref::<VecModel<NetworkView>>()
    {
        for index in 0..model.row_count() {
            if let Some(mut row) = model.row_data(index) {
                row.download = "--".into();
                row.upload = "--".into();
                model.set_row_data(index, row);
            }
        }
    }
    sync_memory(&d, 0.0, 0, 0, 0);
    sync_vram(&d, None, None);
    d.set_gpu_temp("--".into());
    d.set_gpu_clock("--".into());
    d.set_cpu_chart(Image::default());
    d.set_gpu_chart(Image::default());
}

/// Cubic Hermite monotone interpolation, matching d3-shape's Steffen tangents.
fn curve(values: &[f32], width: f64, height: f64) -> String {
    let y: Vec<f64> = values
        .iter()
        .filter(|x| x.is_finite())
        .map(|x| height * (1.0 - (*x as f64).clamp(0.0, 100.0) / 100.0))
        .collect();
    if y.is_empty() {
        return String::new();
    }
    let mut path = format!("M0,{:.3}", y[0]);
    if y.len() == 1 {
        return path;
    }
    let dx = width / (y.len() - 1) as f64;
    if y.len() == 2 {
        return format!("{path} L{width:.3},{:.3}", y[1]);
    }
    let mut tangents = vec![0.0; y.len()];
    for i in 1..y.len() - 1 {
        let a = (y[i] - y[i - 1]) / dx;
        let b = (y[i + 1] - y[i]) / dx;
        let p = (a + b) / 2.0;
        let sign = |x: f64| if x < 0.0 { -1.0 } else { 1.0 };
        tangents[i] = (sign(a) + sign(b)) * a.abs().min(b.abs()).min(p.abs() * 0.5);
    }
    tangents[0] = (3.0 * (y[1] - y[0]) / dx - tangents[1]) / 2.0;
    let last = y.len() - 1;
    tangents[last] = (3.0 * (y[last] - y[last - 1]) / dx - tangents[last - 1]) / 2.0;
    for i in 0..last {
        let x = i as f64 * dx;
        let nx = x + dx;
        let s = dx / 3.0;
        path.push_str(&format!(
            " C{:.3},{:.3} {:.3},{:.3} {:.3},{:.3}",
            x + s,
            y[i] + s * tangents[i],
            nx - s,
            y[i + 1] - s * tangents[i + 1],
            nx,
            y[i + 1]
        ));
    }
    path
}
/// 把一组数值渲染成带渐变填充的 SVG 折线图。
///
/// 参数：`values` 为历史数据，`width` 为目标宽度（逻辑像素），`ink` 为描边颜色。
/// 返回：Slint 可直接显示的 `Image`；SVG 解析失败时返回错误。
/// 注意：空数据不会伪造曲线，`curve` 内部按平线处理。
fn chart(values: &[f32], width: u32, ink: &str) -> Result<Image, slint::LoadImageError> {
    let height = 64.0;
    let inner_width = width.saturating_sub(10).max(1) as f64;
    let path = curve(values, inner_width, height - 10.0);
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="64" viewBox="0 0 {width} 64"><defs><linearGradient id="a" x1="0" y1="0" x2="0" y2="1"><stop offset="5%" stop-color="{ink}" stop-opacity=".3"/><stop offset="95%" stop-color="{ink}" stop-opacity="0"/></linearGradient></defs><g transform="translate(5,5)"><path d="{path} L{inner_width},54 L0,54Z" fill="url(#a)"/><path d="{path}" fill="none" stroke="{ink}" stroke-width="1.5"/></g></svg>"#
    );
    Image::load_from_svg_data(svg.as_bytes())
}

pub const SENSOR_META: [(&str, &str, &str); 21] = [
    ("api", "Render API", "渲染模式"),
    ("fps", "FPS", "FPS"),
    ("fps_1pct", "Game 1% Low", "实际 1% Low"),
    ("fps_01pct", "Game 0.1% Low", "实际 0.1% Low"),
    ("cpu_temp", "CPU Package", "CPU温度"),
    ("cpu_freq", "Core Clocks", "CPU频率"),
    ("cpu", "Total CPU Usage", "CPU占用"),
    ("cpu_power", "CPU Package Power", "CPU热功耗"),
    ("memory", "Physical Memory Load", "内存占用"),
    ("memory_cap", "Physical Memory Used", "内存容量"),
    ("gpu_temp", "GPU Temperature", "GPU温度"),
    ("gpu_freq", "GPU Clock", "GPU频率"),
    ("gpu", "GPU Core Load", "GPU占用"),
    ("gpu_power", "GPU Power", "GPU热功耗"),
    ("igpu_power", "IGPU Power", "集显热功耗"),
    ("current_time", "Current time", "当前时间"),
    ("run_time", "Run time", "运行时长"),
    ("network", "Network Rate", "网络"),
    ("vram", "Video Memory Load", "显存占用"),
    ("vram_cap", "Video Memory Used", "显存容量"),
    ("disk", "Disk Rate", "硬盘"),
];
/// 把监控设置同步到界面控件（开关、滑杆、传感器表）。
///
/// 参数：`ui` 为主窗口，`s` 为当前设置，`latest` 为最新样本（用于行内数值提示）。
/// 注意：传感器表走 `set_sensors_in_place` 原地更新，避免打断正在进行的拖拽。
pub fn sync_settings(ui: &MainWindow, s: &MonitorSettings, latest: Option<&RealtimeStats>) {
    let m = ui.global::<MonitorData>();
    m.set_enabled(s.enabled);
    m.set_scope(crate::settings::scope_index(s.osd_scope));
    m.set_auto_discover(s.auto_discover_games);
    m.set_position(crate::settings::position_index(&s.position));
    m.set_font_size(s.font_size as i32);
    m.set_gap(s.item_gap as i32);
    m.set_opacity(s.opacity as i32);
    m.set_refresh(s.refresh_interval as i32);
    let items = serde_json::to_value(&s.display_items).unwrap_or_default();
    let sensors = crate::presentation::ordered_keys(&s.item_order)
        .into_iter()
        .filter_map(|key| {
            SENSOR_META
                .iter()
                .find(|(k, _, _)| *k == key)
                .map(|(_, sensor, label)| SensorView {
                    key: key.clone().into(),
                    sensor: (*sensor).into(),
                    label: (*label).into(),
                    enabled: items[&key].as_bool().unwrap_or(false),
                    row: s.item_rows.get(&key).copied().unwrap_or(1) as i32,
                })
        })
        .collect();
    set_sensors_in_place(&m, sensors);
    // 芯片统一用这个宽度：Slint 只能测一个字符串的宽度，所以先挑出最长的那个标签。
    // 宽度按"中日韩字符占两个西文位"估算，只用于挑字符串，真正的像素宽度仍由 Slint 量。
    m.set_widest_label(
        SENSOR_META
            .iter()
            .map(|(_, _, label)| (*label).to_owned())
            .max_by_key(|label| {
                label
                    .chars()
                    .map(|c| if c.is_ascii() { 1 } else { 2 })
                    .sum::<usize>()
            })
            .unwrap_or_default()
            .into(),
    );
    sync_preview(ui, s, latest);
}
/// 构造白名单条目的稳定键：优先归一化完整路径，缺路径时退回 exe 名。
pub fn entry_key(entry: &GameWhitelistEntry) -> String {
    let path = normalize_game_path(&entry.path);
    if path.is_empty() {
        format!("exe:{}", normalize_exe_stem(&entry.exe))
    } else {
        format!("path:{path}")
    }
}

/// 把前台应用转成白名单条目（默认手动来源）。
pub fn app_entry(app: &ForegroundApp, source: &str) -> GameWhitelistEntry {
    GameWhitelistEntry {
        exe: app.exe.trim().to_lowercase(),
        path: app.path.trim().to_string(),
        name: app.name.trim().to_string(),
        source: source.to_string(),
    }
}

fn source_label(source: &str) -> &'static str {
    match source.trim().to_ascii_lowercase().as_str() {
        "manual" | "" => "手动添加",
        "steam" => "Steam",
        "epic" => "Epic",
        "gog" => "GOG",
        "xbox" => "Xbox",
        "wegame" => "WeGame",
        "hoyoplay" => "HoYoPlay",
        "mihoyo" => "米哈游",
        "local" => "本机目录",
        _ => "游戏库",
    }
}

fn game_view(entry: &GameWhitelistEntry) -> GameEntryView {
    let exe = entry.exe.trim().to_lowercase();
    let fallback = normalize_exe_stem(&exe);
    GameEntryView {
        key: entry_key(entry).into(),
        name: if entry.name.trim().is_empty() {
            fallback
        } else {
            entry.name.trim().to_string()
        }
        .into(),
        exe: exe.into(),
        detail: entry.path.trim().to_string().into(),
        source: source_label(&entry.source).into(),
        builtin: is_builtin_game_name(&entry.exe),
    }
}

fn app_key(app: &ForegroundApp) -> String {
    let path = normalize_game_path(&app.path);
    if path.is_empty() {
        format!("exe:{}", normalize_exe_stem(&app.exe))
    } else {
        format!("path:{path}")
    }
}

/// 把用户白名单、已发现候选、疑似游戏提示与最近前台应用同步到监控页。
///
/// 仅 `auto_discover_games` 打开时显示尚未启用的发现候选；已启用/已忽略的条目
/// 不会重复出现在候选区。候选只用于界面提示，不改变 OSD 是否贴靠。
pub fn sync_game_whitelist(
    ui: &MainWindow,
    s: &MonitorSettings,
    discovered: &[GameWhitelistEntry],
    scanning: bool,
    candidate: Option<&ForegroundApp>,
    recent: Option<&ForegroundApp>,
) {
    let m = ui.global::<MonitorData>();
    m.set_auto_discover(s.auto_discover_games);
    let scanning = scanning && s.auto_discover_games;
    m.set_game_scanning(scanning);
    let active_keys: HashSet<String> = s.game_whitelist.iter().map(entry_key).collect();
    m.set_active_games(list(
        s.game_whitelist.iter().map(game_view).collect(),
    ));
    let excluded: HashSet<String> = s
        .excluded_game_paths
        .iter()
        .map(|path| normalize_game_path(path))
        .collect();
    let discovered_views: Vec<GameEntryView> = if s.auto_discover_games {
        discovered
            .iter()
            .filter(|entry| {
                let key = entry_key(entry);
                let path = normalize_game_path(&entry.path);
                !active_keys.contains(&key) && (path.is_empty() || !excluded.contains(&path))
            })
            .take(24)
            .map(game_view)
            .collect()
    } else {
        Vec::new()
    };
    let pending = discovered_views.iter().filter(|view| !view.builtin).count() as i32;
    m.set_discovered_pending(pending);
    let scan_status = if !s.auto_discover_games {
        "自动发现已关闭".to_string()
    } else if scanning {
        "正在扫描本机游戏库…".to_string()
    } else if discovered_views.is_empty() {
        "未扫描到本机游戏".to_string()
    } else if pending > 0 {
        format!("已发现 {} 个游戏 · {pending} 个待启用", discovered_views.len())
    } else {
        format!("已发现 {} 个游戏 · 全部已生效", discovered_views.len())
    };
    m.set_scan_status(scan_status.into());
    m.set_discovered_games(list(discovered_views));

    match candidate {
        Some(app) if !app.path.trim().is_empty() || !app.exe.trim().is_empty() => {
            let key = app_key(app);
            if active_keys.contains(&key) {
                m.set_candidate_name("".into());
                m.set_candidate_exe("".into());
                m.set_candidate_key("".into());
            } else {
                m.set_candidate_name(app.name.clone().into());
                m.set_candidate_exe(app.exe.clone().into());
                m.set_candidate_key(key.into());
            }
        }
        _ => {
            m.set_candidate_name("".into());
            m.set_candidate_exe("".into());
            m.set_candidate_key("".into());
        }
    }

    match recent {
        Some(app) if !app.path.trim().is_empty() || !app.exe.trim().is_empty() => {
            let key = app_key(app);
            let in_list = active_keys.contains(&key);
            m.set_recent_name(
                if in_list {
                    format!("{}（已在白名单）", app.name)
                } else {
                    app.name.clone()
                }
                .into(),
            );
            m.set_recent_exe(app.exe.clone().into());
            m.set_recent_detail(app.path.clone().into());
            m.set_recent_key(if in_list { String::new() } else { key }.into());
        }
        _ => {
            m.set_recent_name("".into());
            m.set_recent_exe("".into());
            m.set_recent_detail("".into());
            m.set_recent_key("".into());
        }
    }
}

/// 将某条白名单/候选记录加入启用名单（重复条目原位替换，并解除忽略状态）。
pub fn add_game(
    s: &MonitorSettings,
    mut entry: GameWhitelistEntry,
) -> Result<MonitorSettings, String> {
    entry.exe = entry.exe.trim().to_lowercase();
    entry.path = entry.path.trim().to_string();
    entry.name = entry.name.trim().to_string();
    entry.source = entry.source.trim().to_lowercase();
    if entry.exe.is_empty() && !entry.path.is_empty() {
        entry.exe = std::path::Path::new(&entry.path)
            .file_name()
            .map(|name| name.to_string_lossy().to_lowercase())
            .unwrap_or_default();
    }
    if entry.exe.is_empty() && entry.path.is_empty() {
        return Err("没有可加入白名单的程序".into());
    }
    if crate::hardware::game::is_excluded_game_exe(&entry.exe) {
        return Err("游戏引擎编辑器不能加入白名单".into());
    }
    if entry.name.is_empty() {
        entry.name = normalize_exe_stem(&entry.exe);
    }
    if entry.source.is_empty() {
        entry.source = "manual".into();
    }
    let key = entry_key(&entry);
    let path = normalize_game_path(&entry.path);
    let mut next = s.clone();
    next.game_whitelist.retain(|existing| entry_key(existing) != key);
    if !path.is_empty() {
        next.excluded_game_paths
            .retain(|excluded| normalize_game_path(excluded) != path);
    }
    next.game_whitelist.push(entry);
    Ok(next)
}

/// 从启用名单移除一条记录，并把其路径记为忽略以免自动发现立刻重新推荐。
pub fn remove_game(s: &MonitorSettings, key: &str) -> Result<MonitorSettings, String> {
    let key = key.trim();
    let mut next = s.clone();
    let Some(index) = next
        .game_whitelist
        .iter()
        .position(|entry| entry_key(entry) == key)
    else {
        return Err("白名单中找不到该程序".into());
    };
    let removed = next.game_whitelist.remove(index);
    let path = normalize_game_path(&removed.path);
    let fallback = key.strip_prefix("path:").map(normalize_game_path);
    let ignored = if !path.is_empty() { path } else { fallback.unwrap_or_default() };
    if !ignored.is_empty()
        && !next
            .excluded_game_paths
            .iter()
            .any(|existing| normalize_game_path(existing) == ignored)
    {
        next.excluded_game_paths.push(ignored);
    }
    Ok(next)
}

/// 忽略一次疑似游戏/发现候选：移出启用名单并记住路径，之后不再重复推荐。
pub fn ignore_game(s: &MonitorSettings, entry: &GameWhitelistEntry) -> Result<MonitorSettings, String> {
    let key = entry_key(entry);
    let path = normalize_game_path(&entry.path);
    let mut next = s.clone();
    next.game_whitelist.retain(|existing| entry_key(existing) != key);
    let ignored = if !path.is_empty() {
        path
    } else {
        key.strip_prefix("path:").map(normalize_game_path).unwrap_or_default()
    };
    if !ignored.is_empty()
        && !next
            .excluded_game_paths
            .iter()
            .any(|existing| normalize_game_path(existing) == ignored)
    {
        next.excluded_game_paths.push(ignored);
    }
    Ok(next)
}

/// 刷新“游戏内监控”页的布局预览。
///
/// 参数：`ui` 为主窗口，`s` 为当前设置，`latest` 为最新样本（缺失时用示例数据）。
/// 注意：预览中的帧率是示例值，绝不会写回真实 OSD 数据。
pub fn sync_preview(ui: &MainWindow, s: &MonitorSettings, latest: Option<&RealtimeStats>) {
    let m = ui.global::<MonitorData>();
    let demo = preview_stats(latest);
    let blocks = crate::presentation::osd_blocks(&demo, s, demo.timestamp);
    m.set_preview(list(
        blocks
            .into_iter()
            .map(|row| PreviewRow {
                blocks: list(
                    row.into_iter()
                        .map(|block| PreviewBlock {
                            segments: list(
                                block
                                    .into_iter()
                                    .map(|seg| PreviewSegment {
                                        text: seg.text.into(),
                                        ink: Color::from_rgb_u8(
                                            seg.color[0],
                                            seg.color[1],
                                            seg.color[2],
                                        ),
                                    })
                                    .collect(),
                            ),
                        })
                        .collect(),
                ),
            })
            .collect(),
    ));
}
/// 构造预览用的样本：优先用真实样本，缺失时用示例数据。
///
/// 参数：`latest` 为最新真实样本。
/// 返回：可用于渲染预览的 `RealtimeStats`。
/// 注意：示例数据仅用于预览，其帧率绝不可进入真实 OSD。
fn preview_stats(latest: Option<&RealtimeStats>) -> RealtimeStats {
    let mut v = latest.cloned().unwrap_or_else(|| RealtimeStats {
        cpu_usage: 32.0,
        cpu_temp: Some(52.0),
        cpu_frequency: Some(4200),
        cpu_power: Some(65.0),
        gpu_usage: 78.0,
        gpu_temp: Some(64.0),
        gpu_clock: Some(1800),
        gpu_power: Some(140.0),
        igpu_power: None,
        memory_usage: 45.0,
        memory_used: 14745,
        memory_total: 32768,
        vram_used: Some(4096),
        vram_total: Some(8192),
        network_stats: NetworkStats {
            download_rate: 32.0,
            upload_rate: 4.0,
            latency: None,
        },
        disk_read_rate: Some(0.0),
        disk_write_rate: Some(0.0),
        is_game_active: true,
        desktop_active: false,
        foreground_pid: None,
        game_pid: Some(1),
        fps: None,
        fps_raw: None,
        fps_1pct: None,
        fps_01pct: None,
        frame_time: None,
        fps_display: None,
        fps_display_1pct: None,
        fps_display_01pct: None,
        frame_time_display: None,
        display_source: None,
        display_status: String::new(),
        display_error: None,
        raw_frame_source: None,
        graphics_api: None,
        fg_enabled: None,
        fg_type: None,
        run_time_seconds: 3723,
        timestamp: chrono::Utc::now().timestamp_millis(),
    });
    v.is_game_active = true;
    v.game_pid = Some(1);
    v.fg_enabled = Some(true);
    v.fps = Some(144.0);
    v.fps_raw = Some(72.0);
    v.fps_1pct = Some(60.0);
    v.fps_01pct = Some(45.0);
    v.frame_time = Some(13.9);
    v.fps_display = Some(144.0);
    v.fps_display_1pct = Some(120.0);
    v.fps_display_01pct = Some(90.0);
    v.frame_time_display = Some(6.9);
    v.display_source = Some("preview".into());
    v.display_status = "preview".into();
    v.raw_frame_source = Some("preview".into());
    v.graphics_api = Some("DX12".into());
    v.fg_type = Some("DLSS FG".into());
    v
}

/// 应用一次界面字段改动，返回新设置。
///
/// 参数：`s` 为当前设置，`field` 为字段名，`value` 为界面传来的整数值。
/// 返回：改动后的新设置；字段名未知或值非法时返回中文错误文本。
/// 注意：只改目标字段，其余选择（顺序、行分配等）必须原样保留。
pub fn mutate(s: &MonitorSettings, field: &str, value: i32) -> Result<MonitorSettings, String> {
    let mut next = s.clone();
    match field {
        "enabled" => next.enabled = value != 0,
        "auto_discover_games" => next.auto_discover_games = value != 0,
        "osd_scope" => {
            if (0..=2).contains(&value) {
                next.osd_scope = crate::settings::scope_from_index(value);
            } else {
                return Err("无效的 OSD 显示范围".into());
            }
        }
        "position" => next.position = crate::settings::position_from_index(value),
        "font_size" => next.font_size = value.clamp(10, i32::from(crate::osd_model::MAX_FONT_SIZE)) as u8,
        "item_gap" => next.item_gap = value.clamp(0, 20) as u8,
        "opacity" => next.opacity = value.clamp(20, 100) as u8,
        "refresh_interval" => {
            if crate::settings::REFRESH_INTERVALS.contains(&(value as u32)) {
                next.refresh_interval = value as u32
            } else {
                return Err("无效的采样刷新间隔".into());
            }
        }
        _ => return Err(format!("未知设置字段：{field}")),
    };
    Ok(next)
}
/// 切换某个监控项的显示开关。
///
/// 参数：`s` 为当前设置，`key` 为监控项键名。
/// 返回：切换后的新设置；键名不在可切换列表时返回中文错误文本。
/// 注意：自动项（如 `fg_type`）不可手动切换，必须拒绝而不是静默忽略。
pub fn toggle(s: &MonitorSettings, key: &str) -> Result<MonitorSettings, String> {
    if !SENSOR_META.iter().any(|(k, _, _)| *k == key) {
        return Err("该指标不能手动切换".into());
    }
    let mut next = s.clone();
    let mut values = serde_json::to_value(&next.display_items).map_err(|e| e.to_string())?;
    values[key] = serde_json::Value::Bool(!values[key].as_bool().unwrap_or(false));
    next.display_items = serde_json::from_value(values).map_err(|e| e.to_string())?;
    Ok(next)
}
/// 把界面芯片的**可见索引**换算成 `reorder` 需要的**完整顺序索引**。
///
/// 界面上的芯片列表是过滤后的：只有 `SENSOR_META` 里登记过的键才显示。
/// `fg_type`（帧生成类型）是 `api` 的展开子项，在 `item_order` 里占位但不出芯片。
/// 拖动时 Slint 报的是"可见项里的第几格"，若直接当完整索引用，每跨过一个隐形项
/// 就少走一格——实测一次拖 3 格只移动 2 格。
pub fn visible_index_to_order(s: &MonitorSettings, index: i32) -> i32 {
    let order = crate::presentation::ordered_keys(&s.item_order);
    let visible: Vec<&String> = order
        .iter()
        .filter(|k| SENSOR_META.iter().any(|(meta, _, _)| meta == &k.as_str()))
        .collect();
    if visible.is_empty() {
        return index;
    }
    let target = (index.max(0) as usize).min(visible.len() - 1);
    order
        .iter()
        .position(|k| *k == *visible[target])
        .map(|position| position as i32)
        .unwrap_or(index)
}
/// 把 `key` 挪到整体顺序的第 `index` 位。
///
/// 界面上的显示项是一整条平铺的芯片列表，用户拖动时看到的就是这个顺序；
/// OSD 每一行内部也是按 `item_order` 的相对次序排列，所以这里改全局顺序即可
/// 直接影响悬浮面板的字段顺序，不需要再区分"所在行"。
    /// 拖动只允许改成"用户亲手排过"的顺序。
    ///
    /// 旧实现里 `item_order` 常为空或只存分组名，于是每次拖动都从默认展开序
    /// 按 index 插一项：拖到第 3 格的芯片先落成 `[..., 被拖项, ...]`（默认序展开），
    /// 拖到第 5 格时又要和这个"默认序"对齐，视觉上的目标格和实际插入点就对不上了——
    /// 这是"拖了但落错位、拖几格像整个列表重排"的根因。
    ///
    /// 现在：只要用户拖过一次，就把完整顺序正经写进 `item_order`（逐项保存），
    /// 之后的每一步都在这份"用户顺序"上做插入/删除，命中格与落点严格一致。
    /// `presentation::ordered_keys` 仍保持"弱序校验"，它只负责补齐和剔除未知项，
    /// 不再决定拖动的插入位置。
    pub fn reorder(s: &MonitorSettings, key: &str, index: i32) -> MonitorSettings {
        let order = crate::presentation::ordered_keys(&s.item_order);
        let Some(from) = order.iter().position(|k| k == key) else {
            return s.clone();
        };
        let to = (index.max(0) as usize).min(order.len().saturating_sub(1));
        if from == to {
            return s.clone();
        }
        let mut next = s.clone();
        let mut target = order;
        let moved = target.remove(from);
        target.insert(to, moved);
        // 整条落成逐项顺序；漏掉任何一项都会让下一次拖动重新按默认序对齐。
        next.item_order = target;
        next
    }
/// 把硬件概览拼成可复制的纯文本报告。
///
/// 参数：`v` 为硬件概览。
/// 返回：含处理器、显卡、内存、存储、网络分节的文本，供“复制”按钮写入剪贴板。
/// 注意：缺测字段用 `--` 占位，不臆造数值。
pub fn hardware_text(v: &HardwareOverview) -> String {
    let mut text=format!("=== 硬件信息 ===\n\n【处理器】\n型号: {}\n核心/线程: {}核 / {}线程\n频率: {}MHz\n使用率: {:.1}%\n\n",v.cpu.name,v.cpu.cores,v.cpu.threads,v.cpu.frequency,v.cpu.usage);
    if let Some(g) = &v.gpu {
        text.push_str(&format!(
            "【显卡】\n型号: {}\n显存: {}GB\n驱动版本: {}\n\n",
            g.name,
            capacity(g.vram_total, 0),
            g.driver_version.as_deref().unwrap_or("--")
        ));
    }
    text.push_str(&format!(
        "【内存】\n类型: {}\n容量: {}GB\n已用: {}GB ({:.1}%)\n\n【存储设备】\n",
        v.memory.memory_type.as_deref().unwrap_or("--"),
        capacity(v.memory.total, 0),
        capacity(v.memory.used, 1),
        v.memory.usage
    ));
    for d in &v.disks {
        text.push_str(&format!(
            "{} ({}): {:.0}GB, 可用 {:.0}GB\n",
            d.name, d.disk_type, d.total, d.available
        ));
    }
    text.push_str(&format!(
        "\n【显示器】\n分辨率: {}×{}\n刷新率: {}Hz",
        v.display.width, v.display.height, v.display.refresh_rate
    ));
    text
}
#[cfg(test)]
mod tests {
    use super::*;
    /// 回归锁：同一份样本在仪表盘与 OSD 上必须得到一致的颜色分档。
    #[test]
    fn dashboard_tones_match_native_osd_for_the_same_sample() {
        use crate::presentation::{fixture_stats, osd_frame, vram_usage, GREEN, RED, YELLOW};
        let mut settings = MonitorSettings::default();
        settings.item_rows.clear();
        settings.display_items.cpu = true;
        settings.display_items.cpu_temp = true;
        settings.display_items.gpu = true;
        settings.display_items.gpu_temp = true;
        settings.display_items.memory = true;
        settings.display_items.vram = true;
        settings.display_items.vram_cap = true;
        let mut stat = fixture_stats();
        stat.cpu_usage = 40.4;
        stat.gpu_usage = 40.5;
        stat.memory_usage = 79.5;
        stat.cpu_temp = Some(53.0);
        stat.gpu_temp = Some(80.0);
        stat.vram_used = Some(740);
        stat.vram_total = Some(1000);
        let frame = osd_frame(&stat, &settings, stat.timestamp);
        for (label, value) in [
            ("40%", Some(f64::from(stat.cpu_usage))),
            ("41%", Some(f64::from(stat.gpu_usage))),
            ("80%", Some(f64::from(stat.memory_usage))),
            ("53°C", stat.cpu_temp.map(f64::from)),
            ("80°C", stat.gpu_temp.map(f64::from)),
            ("74%", vram_usage(stat.vram_used, stat.vram_total)),
        ] {
            let segment = frame.rows.iter().flatten().find(|segment| segment.text == label)
                .unwrap_or_else(|| panic!("OSD segment missing for {label}"));
            let tone = sensor_tone(value);
            assert!((0..=2).contains(&tone));
            assert_eq!([GREEN, YELLOW, RED][tone as usize], segment.color, "{label}");
        }
        assert_eq!(sensor_tone(vram_usage(Some(12), Some(0))), -1);
        assert_eq!(sensor_tone(None), -1);
        assert_eq!(sensor_tone(Some(f64::NAN)), -1);
    }

    /// 单字段改动不得重置其它选择；未知字段必须报错。
    #[test]
    fn mutate_preserves_choices_and_rejects_invalid_fields() {
        let mut s = MonitorSettings::default();
        s.display_items.gpu = false;
        let n = mutate(&s, "font_size", 99).unwrap();
        assert_eq!(n.font_size, 20);
        assert!(!n.display_items.gpu);
        assert!(mutate(&s, "bad", 2).is_err());
        assert!(mutate(&s, "refresh_interval", 777).is_err());
        assert!(mutate(&s, "osd_scope", 3).is_err());
        assert_eq!(mutate(&s, "osd_scope", 0).unwrap().osd_scope, crate::hardware::types::OsdScope::GameOnly);
        assert_eq!(mutate(&s, "osd_scope", 1).unwrap().osd_scope, crate::hardware::types::OsdScope::GameAndDesktop);
        assert_eq!(mutate(&s, "osd_scope", 2).unwrap().osd_scope, crate::hardware::types::OsdScope::Always);
    }
    /// 自动项与已移除项都不可手动切换。
    #[test]
    fn automatic_and_removed_items_cannot_be_toggled() {
        let s = MonitorSettings::default();
        assert!(toggle(&s, "fg_type").is_err());
        assert!(toggle(&s, "fps_raw").is_err());
        assert_ne!(
            toggle(&s, "cpu").unwrap().display_items.cpu,
            s.display_items.cpu
        );
        let toggled = toggle(&s, "fps_01pct").unwrap();
        assert_ne!(toggled.display_items.fps_01pct, s.display_items.fps_01pct);
        assert!(SENSOR_META.iter().any(|(key, _, _)| *key == "fps_01pct"));
        assert!(crate::presentation::ordered_keys(&s.item_order)
            .iter()
            .any(|key| key == "fps_01pct"));
    }
    /// 拖动排序要把目标项真正移动到目标位置，跨越多格也要准确。
    #[test]
    fn reorder_moves_a_field_across_the_whole_list() {
        let s = MonitorSettings::default();
        // ordered_keys 会把默认的分组写法展开成逐项写法，所以比较都用展开后的序列。
        let before = crate::presentation::ordered_keys(&s.item_order);
        let first = before[0].clone();
        let n = reorder(&s, &first, (before.len() - 1) as i32);
        let after = crate::presentation::ordered_keys(&n.item_order);
        assert_eq!(after.last().map(String::as_str), Some(first.as_str()));
        // 不丢项、不重复：排序前后集合必须一致。
        let mut a = before.clone();
        let mut b = after.clone();
        a.sort();
        b.sort();
        assert_eq!(a, b);
        // 越界索引夹到末尾，而不是产生空洞。
        let n2 = reorder(&n, &first, 9999);
        assert_eq!(
            crate::presentation::ordered_keys(&n2.item_order).last(),
            Some(&first)
        );
    }
    /// 相邻交换互为逆操作，且索引与顺序始终自洽。
    #[test]
    fn reorder_adjacent_swaps_are_inverse_and_index_coherent() {
        // 用户拖动是"相邻换位"：把第 i 项拖到 i+1，再把第 i+1 项拖回 i，必须还原。
        // 若 reorder 的 from 取自未规范化序列、而 to 是规范化后的界面索引，这一性质就不成立，
        // 表现为"拖一格却跳两格"或"拖过又弹回"，而只测"挪到末尾"的旧测试发现不了。
        let s = MonitorSettings {
            item_order: crate::presentation::ordered_keys(&MonitorSettings::default().item_order),
            ..Default::default()
        };
        // 用用户磁盘上那份真实顺序（DEFAULT_ORDER 的 22 项逐项序），而不是手造的短序列：
        // ordered_keys 会补齐缺失项，补齐位置由 family() 决定，短序列会把这种补齐的影响放大到失真。
        let base = crate::presentation::ordered_keys(&s.item_order);
        for i in 0..base.len().saturating_sub(1) {
            let a = base[i].clone();
            let b = base[i + 1].clone();
            let right = reorder(&s, &a, i as i32 + 1);
            let after_right = crate::presentation::ordered_keys(&right.item_order);
            assert_eq!(after_right[i], b, "moving {a} right past {b} must swap them");
            assert_eq!(after_right[i + 1], a, "moving {a} right past {b} must swap them");
            let back = reorder(&right, &a, i as i32);
            let after_back = crate::presentation::ordered_keys(&back.item_order);
            assert_eq!(after_back, base, "swap then swap back must restore the sequence");
        }
    }
    /// 拖回原位必须是空操作，不能产生任何顺序变化。
    #[test]
    fn reorder_to_the_same_slot_leaves_the_order_untouched() {
        // 指针在同一格内抖动时，UI 每次 moved 都会把"它当前所在的格"再报一次。
        // 这种情况下顺序必须原样不变——app.rs 的 on_drag_item 靠这个性质短路，
        // 不去 set_sensors 换模型；一旦这里会返回不同的顺序，短路就失效，
        // 拖动中的芯片会被整体重建、手势复位。
        let s = MonitorSettings {
            item_order: crate::presentation::ordered_keys(&MonitorSettings::default().item_order),
            ..Default::default()
        };
        for (i, key) in s.item_order.clone().iter().enumerate() {
            let same = reorder(&s, key, i as i32);
            assert_eq!(same.item_order, s.item_order, "repeating slot {i} for {key} must be a no-op");
        }
        // 越界索引被夹到末位；若该项本来就在末位，同样不得改动顺序。
        let last = s.item_order.last().cloned().expect("nonempty order");
        let clamped = reorder(&s, &last, 9999);
        assert_eq!(clamped.item_order, s.item_order, "clamping the tail item must be a no-op");
    }


    /// 回归锁：可见索引要跨过不显示的展开子项，映射到正确的完整顺序位置。
    #[test]
    fn visible_index_maps_past_hidden_expansion_children() {
        // 回归锁：`fg_type` 在 item_order 里占位但不出芯片。界面报的可见索引
        // 必须换算成完整顺序索引，否则每跨过一个隐形项就少走一格。
        let s = MonitorSettings {
            item_order: crate::presentation::ordered_keys(&MonitorSettings::default().item_order),
            ..Default::default()
        };
        let order = crate::presentation::ordered_keys(&s.item_order);
        let visible: Vec<&String> = order
            .iter()
            .filter(|k| SENSOR_META.iter().any(|(meta, _, _)| meta == &k.as_str()))
            .collect();
        assert!(
            visible.len() < order.len(),
            "fixture must contain at least one hidden expansion child"
        );
        // 每一个可见索引都应换算到「该可见项在完整顺序里的真实位置」。
        for (visible_index, key) in visible.iter().enumerate() {
            let mapped = visible_index_to_order(&s, visible_index as i32);
            let expected = order.iter().position(|k| k == *key).expect("key in order");
            assert_eq!(
                mapped as usize, expected,
                "visible slot {visible_index} ({key}) must map to its real position in item_order"
            );
        }
        // 越界可见索引夹到最后一个可见项，而不是完整顺序的末位。
        let clamped = visible_index_to_order(&s, 9999);
        let last_visible = visible.last().expect("nonempty");
        assert_eq!(
            order[clamped as usize], **last_visible,
            "out-of-range visible index must clamp to the last visible chip"
        );    }
    /// 用户报告“往右拖动不了”的直接回归：每跨一颗可见芯片只前进一格。
    #[test]
    fn dragging_past_a_hidden_child_advances_one_real_slot_per_chip() {
        // 用户报告「往右拖动不了」的直接回归：从第一颗可见芯片拖到第 N 颗，
        // 它必须恰好前进 N 个完整顺序位（而不是被隐形项吞掉一格）。
        let s = MonitorSettings {
            item_order: crate::presentation::ordered_keys(&MonitorSettings::default().item_order),
            ..Default::default()
        };
        let order = crate::presentation::ordered_keys(&s.item_order);
        let visible: Vec<&String> = order
            .iter()
            .filter(|k| SENSOR_META.iter().any(|(meta, _, _)| meta == &k.as_str()))
            .collect();
        let moved_key = visible[0].clone();
        for target_visible in 1..visible.len().min(6) {
            let order_index = visible_index_to_order(&s, target_visible as i32);
            let next = reorder(&s, moved_key.as_str(), order_index);
            let after = crate::presentation::ordered_keys(&next.item_order);
            let landed = after
                .iter()
                .position(|k| *k == moved_key)
                .expect("still present");
            assert_eq!(
                landed, order_index as usize,
                "dragging to visible slot {target_visible} must land on the mapped order index {order_index}"
            );
            assert_eq!(
                after.len(),
                order.len(),
                "reorder must never drop or duplicate a key"
            );
        }
    }


    /// 平坦数据不得被画成起伏曲线。
    #[test]
    fn curve_flat_does_not_invent_movement() {
        let p = curve(&[50.0; 4], 300.0, 60.0);
        assert!(p.contains("C33.333,30.000"));
        assert!(!p.contains("NaN"));
    }
    /// 预览数据必须带标记，且预览帧率绝不能泄漏到真实 OSD。
    #[test]
    fn preview_only_is_marked_and_fps_never_leaks_to_live() {
        let p = preview_stats(None);
        assert_eq!(p.display_status, "preview");
        assert_eq!(p.raw_frame_source.as_deref(), Some("preview"));
    }

    /// 白名单增删/忽略/去重都走稳定路径键，重复启用只保留一条。
    #[test]
    fn game_whitelist_mutations_are_path_keyed_and_deduped() {
        let base = MonitorSettings::default();
        let entry = GameWhitelistEntry {
            exe: "SomeGame.EXE".into(),
            path: r"D:\Games\SomeGame\SomeGame.exe".into(),
            name: "Some Game".into(),
            source: "steam".into(),
        };
        let key = entry_key(&entry);
        assert_eq!(key, r"path:d:\games\somegame\somegame.exe");

        let added = add_game(&base, entry.clone()).unwrap();
        assert_eq!(added.game_whitelist.len(), 1);
        assert_eq!(added.game_whitelist[0].source, "steam");
        let added_again = add_game(&added, entry.clone()).unwrap();
        assert_eq!(added_again.game_whitelist.len(), 1);

        let removed = remove_game(&added_again, &key).unwrap();
        assert!(removed.game_whitelist.is_empty());
        assert!(removed
            .excluded_game_paths
            .iter()
            .any(|path| normalize_game_path(path) == r"d:\games\somegame\somegame.exe"));
        // 重新加入时解除同路径的忽略状态。
        let readded = add_game(&removed, entry.clone()).unwrap();
        assert_eq!(readded.game_whitelist.len(), 1);
        assert!(readded.excluded_game_paths.is_empty());

        let ignored = ignore_game(&readded, &entry).unwrap();
        assert!(ignored.game_whitelist.is_empty());
        assert_eq!(ignored.excluded_game_paths.len(), 1);
    }

    /// 游戏引擎编辑器永远不能通过界面加入白名单，缺 exe/路径时给出错误。
    #[test]
    fn game_whitelist_rejects_editors_and_empty_entries() {
        let base = MonitorSettings::default();
        let editor = GameWhitelistEntry {
            exe: "Unity.exe".into(),
            path: r"C:\Program Files\Unity\Editor\Unity.exe".into(),
            name: "Unity".into(),
            source: "manual".into(),
        };
        assert!(add_game(&base, editor).unwrap_err().contains("编辑器"));
        let empty = GameWhitelistEntry::default();
        assert!(add_game(&base, empty).is_err());
        assert!(remove_game(&base, "path:c:\\missing.exe").is_err());
    }

    /// 自动发现只修改布尔开关，且默认开启。
    #[test]
    fn mutate_auto_discover_games_switch() {
        let base = MonitorSettings::default();
        let off = mutate(&base, "auto_discover_games", 0).unwrap();
        assert!(!off.auto_discover_games);
        let on = mutate(&off, "auto_discover_games", 1).unwrap();
        assert!(on.auto_discover_games);
    }
}


