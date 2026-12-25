#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! Rust + Slint native client. Runtime resources and user state have separate explicit roots.
mod app;
mod collector;
mod editor;
mod etw_reap;
mod game_library;
mod hardware;
mod launch_paths;
mod native_ui;
mod osd;
mod osd_model;
mod osd_policy;
mod presentation;
mod sampler;
mod settings;
mod trace;
mod ui_bridge;
mod window_layout;
mod window_probe;

use osd::NativeOverlay;
use osd_model::OsdFrame;
use serde_json::json;
use std::path::PathBuf;
use std::time::Duration;

slint::include_modules!();

#[derive(Default)]
struct Options {
    state_dir: Option<PathBuf>,
    resource_dir: Option<PathBuf>,
    trace: Option<PathBuf>,
    diagnose: bool,
    osd_smoke: bool,
    /// 诊断用：`--osd-smoke` 显示 OSD 后停留这么多毫秒再缩小/隐藏，便于外部截图。
    /// 不参与正常启动路径；仅 `--diagnose --osd-smoke` 生效。
    osd_hold_ms: Option<u64>,
    show_osd: bool,
    /// 诊断用：把悬浮面板贴到指定进程的窗口客户区，用来在没有游戏时验证贴合效果。
    osd_anchor_pid: Option<u32>,
    hardware_only: bool,
    auto_close: Option<u64>,
    help: bool,
}
impl Options {
    /// 解析命令行参数。
    ///
    /// 返回：成功时得到完整选项；参数缺失、类型不符或越界时返回中文错误文本。
    /// 注意：未知参数一律报错而不是忽略，避免验收脚本拼错参数却静默跑默认路径。
    fn parse() -> Result<Self, String> {
        let mut result = Self::default();
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--state-dir" => {
                    result.state_dir =
                        Some(PathBuf::from(args.next().ok_or("--state-dir 缺少路径")?))
                }
                "--resource-dir" => {
                    result.resource_dir =
                        Some(PathBuf::from(args.next().ok_or("--resource-dir 缺少路径")?))
                }
                "--trace" => {
                    result.trace = Some(PathBuf::from(args.next().ok_or("--trace 缺少路径")?))
                }
                "--diagnose" => result.diagnose = true,
                "--osd-smoke" => result.osd_smoke = true,
                "--osd-hold-ms" => {
                    let ms: u64 = args
                        .next()
                        .ok_or("--osd-hold-ms 缺少毫秒数")?
                        .parse()
                        .map_err(|_| "--osd-hold-ms 必须是整数毫秒")?;
                    if !(1..=60_000).contains(&ms) {
                        return Err("--osd-hold-ms 范围为 1..60000 毫秒".into());
                    }
                    result.osd_hold_ms = Some(ms);
                }
                "--show-osd" => result.show_osd = true,
                "--osd-anchor-pid" => {
                    let pid: u32 = args
                        .next()
                        .ok_or("--osd-anchor-pid 缺少进程号")?
                        .parse()
                        .map_err(|_| "--osd-anchor-pid 必须是进程号")?;
                    result.osd_anchor_pid = Some(pid);
                }
                "--hardware-only" => result.hardware_only = true,
                "--auto-close" => {
                    let seconds: u64 = args
                        .next()
                        .ok_or("--auto-close 缺少秒数")?
                        .parse()
                        .map_err(|_| "--auto-close 必须是整数秒")?;
                    if !(1..=3600).contains(&seconds) {
                        return Err("--auto-close 范围为 1..3600 秒".into());
                    }
                    result.auto_close = Some(seconds);
                }
                "--help" | "-h" => result.help = true,
                _ => return Err(format!("未知参数：{arg}")),
            }
        }
        Ok(result)
    }
    /// 解析运行时资源根目录（`lhm-bridge.exe` 与 `tools/PresentMon-…` 所在目录）。
    ///
    /// 返回：显式 `--resource-dir` 优先，否则仅取可执行文件同级目录。
    /// 开发运行须显式传资源目录；发行不能借编译机源码路径掩盖漏打包。
    fn resources(&self) -> Result<PathBuf, String> {
        if let Some(path) = &self.resource_dir {
            if !path.is_absolute() {
                return Err("--resource-dir 必须是绝对路径".into());
            }
            return Ok(path.clone());
        }
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let parent = exe.parent().ok_or("可执行文件没有父目录")?;
        Ok(parent.to_path_buf())
    }
    /// 解析本实例的配置目录。
    ///
    /// 返回：显式 `--state-dir` 优先，否则为 `%LOCALAPPDATA%\NanoStatNativePrototype`。
    /// 注意：与 WebView2 原版配置目录完全隔离，不读取也不写入原版设置。
    fn state(&self) -> Result<PathBuf, String> {
        if let Some(path) = &self.state_dir {
            if !path.is_absolute() {
                return Err("--state-dir 必须是绝对路径".into());
            }
            return Ok(path.clone());
        }
        Ok(dirs::data_local_dir()
            .ok_or("无法找到本用户独立配置目录")?
            .join("NanoStatNativePrototype"))
    }
}

/// 运行诊断模式并把 JSON 报告打印到标准输出。
///
/// 参数：`options` 已解析的命令行选项；`--osd-smoke` 为真时还会创建真实 OSD
/// 并执行无输入验收与配置往返。
/// 返回：任一环节失败时返回中文错误文本。
/// 副作用：会启动采集子进程、可能写入显式指定的隔离配置目录、向标准输出打印 JSON。
/// 注意：本函数只在 `--diagnose` / `--osd-smoke` 路径执行，不影响正常 GUI 启动。
fn run_diagnostics(options: &Options) -> Result<(), String> {
    let info = collector::start(&options.resources()?, !options.hardware_only);
    let result = (|| -> Result<serde_json::Value, String> {
        let overview = hardware::get_hardware_overview();
        let first = hardware::get_realtime_stats();
        std::thread::sleep(Duration::from_millis(600)); // Real CPU counter sampling interval.
        let second = hardware::get_realtime_stats();
        let (mut store, warning) = settings::SettingsStore::open(&options.state()?);
        let mut settings = store.current.clone();
        let mut report = json!({"prototype":"Slint + Rust, no WebView2 UI", "pid":std::process::id(),
            "elevated":info.elevated,"bridge_started":info.bridge_available,"presentmon_configured":info.presentmon_configured,
            "notices":info.notices,"overview":overview,"samples":[first,&second],"settings_warning":warning});
        if options.osd_smoke {
            settings.enabled = true;
            let mut overlay = NativeOverlay::new()?;
            let probe = (|| -> Result<serde_json::Value, String> {
                overlay.sender().update(
                    presentation::osd_frame(
                        &second,
                        &settings,
                        chrono::Utc::now().timestamp_millis(),
                    ),
                    presentation::overlay_config(&settings),
                )?;
                overlay.wait_for_idle(Duration::from_secs(3))?;
                let shown = overlay.diagnostics();
                // 截图辅助：OSD 此刻已经在屏幕上，等外部工具抓完再继续往下跑。
                if let Some(ms) = options.osd_hold_ms {
                    if shown.visible {
                        std::thread::sleep(Duration::from_millis(ms));
                    }
                }
                let verification = overlay.verify_no_input()?;
                if !(shown.visible
                    && verification.layered
                    && verification.topmost
                    && verification.mouse_passthrough
                    && verification.no_activate
                    && verification.hittest == -1
                    && verification.foreground_unchanged
                    && verification.foreground_unchanged_on_last_show == Some(true))
                {
                    return Err(format!(
                        "原生 OSD no-input 验收失败：{}",
                        serde_json::to_string(&verification).map_err(|e| e.to_string())?
                    ));
                }
                // Persist only in the explicitly isolated native state directory and reopen it.
                store.commit(settings.clone())?;
                let reopened = settings::SettingsStore::open(&options.state()?).0;
                if !reopened.current.enabled || reopened.current.font_size != settings.font_size {
                    return Err("隔离配置往返失败".into());
                }
                overlay
                    .sender()
                    .update(OsdFrame::default(), presentation::overlay_config(&settings))?;
                overlay.wait_for_idle(Duration::from_secs(3))?;
                if overlay.diagnostics().visible {
                    return Err("空样本帧未隐藏 OSD".into());
                }
                Ok(
                    json!({"shown":shown,"verification":verification,"hidden_after_empty":overlay.diagnostics(),"settings_round_trip":true}),
                )
            })();
            let shutdown = overlay.shutdown();
            report["osd"] = probe?;
            shutdown?;
            report["osd_shutdown_confirmed"] = json!(true);
        }
        Ok(report)
    })();
    let cleanup = collector::shutdown();
    let mut report = result?;
    report["collector_cleanup_error"] = json!(cleanup.as_ref().err());
    println!(
        "{}",
        serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?
    );
    cleanup
}

/// 进程入口：按参数分派到诊断模式或正常 GUI。
///
/// 返回：正常退出返回 `Ok`；参数错误、初始化失败等返回中文错误文本。
/// 注意：诊断分支不创建 Slint 窗口，GUI 分支不打印 JSON，两条路径互不干扰。
fn run() -> Result<(), String> {
    let options = Options::parse()?;
    if options.help {
        println!("NanoStat native prototype\n--diagnose [--osd-smoke] --state-dir ABSOLUTE_PATH --resource-dir ABSOLUTE_PATH\n--osd-hold-ms MS (1..60000, only with --diagnose --osd-smoke: keep the shown OSD on screen for MS before hiding)\n--show-osd (temporary) --hardware-only --auto-close SECONDS --trace NEW_ABSOLUTE_PATH\nDefault state: %LOCALAPPDATA%/NanoStatNativePrototype; original NanoStat settings are not modified.");
        return Ok(());
    }
    if options.diagnose || options.osd_smoke {
        run_diagnostics(&options)
    } else {
        app::run(options)
    }
}
/// 真正的进程入口：把 `run` 的错误打印到标准错误并以退出码 1 结束。
///
/// 注意：release 构建使用 `windows_subsystem = "windows"`，标准错误在无控制台时
/// 不可见，因此失败诊断要优先看 `--trace` 输出而不是 stderr。
fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod option_tests {
    use super::*;

    #[test]
    fn default_resources_are_exe_siblings_not_the_build_checkout() {
        let exe = std::env::current_exe().unwrap();
        assert_eq!(
            Options::default().resources().unwrap(),
            exe.parent().unwrap()
        );
    }

    #[test]
    fn resource_override_is_explicit_and_never_uses_cwd() {
        let mut options = Options {
            resource_dir: Some(PathBuf::from("relative-resource")),
            ..Default::default()
        };
        assert!(options.resources().is_err());
        let absolute = std::env::temp_dir().join("nanostat-explicit-resource-test");
        options.resource_dir = Some(absolute.clone());
        assert_eq!(options.resources().unwrap(), absolute);
    }
}
