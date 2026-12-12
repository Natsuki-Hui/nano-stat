//! Build-only adapter. Original hardware files are read-only; output belongs to OUT_DIR.
//! Compile these transformation tests independently with `rustc --test build-support.rs`.

use std::fs;
use std::path::{Path, PathBuf};

const MODULES: &[(&str, &str)] = &[
    ("pub", "api_detect"),
    ("pub", "cpu"),
    ("pub", "disk"),
    ("pub", "display"),
    ("pub", "etw_sessions"),
    ("pub", "fps"),
    ("", "frame_stats"),
    ("pub", "game"),
    ("pub", "gpu"),
    ("pub", "lhm"),
    ("pub", "memory"),
    ("pub", "network"),
    ("pub", "presentmon"),
    ("", "presentmon_data"),
    ("pub", "types"),
];

/// Repo-relative location of the parked WebView2 application (`native/app/` at
/// the repo root). Only its hardware collector sources are read; everything else
/// in that tree -- the React frontend, the Tauri shell around `lib.rs`/`main.rs`,
/// the bundled PresentMon -- is build material this prototype does not use.
const SOURCE_APP: &str = "native";
/// 资源根在源码根下的一级子目录：`<manifest>/../native/app`。原 Tauri crate 的
/// `CARGO_MANIFEST_DIR` 就是这一层，`tools/PresentMon-…` 与 `lhm-bridge.exe` 都在它下面。
const RESOURCE_SUBDIR: &str = "app";
/// WebView2-side frontend directory inside `SOURCE_APP`; the adapter never enters it.
/// Hardware sources inside `SOURCE_APP`, i.e. `<manifest>/../native/app/src/hardware`.
const SOURCE_HARDWARE: &str = "app/src/hardware";
/// 资源根（桥与 `tools/PresentMon-…` 所在目录）：`<manifest>/../native/app`。
/// `mod.rs` of the hardware module, relative to the app root (`native/`).
const SOURCE_MODULE: &str = "app/src/hardware/mod.rs";

/// Called by the prototype's build.rs. No dependency on Tauri, Slint, or build libraries.
pub fn prepare() -> Result<(), String> {
    // Everything the adapter touches lives at the bottom of this module, next to
    // the constants that describe it; the fallible setup is in `prepare_setup()`.
    prepare_setup()
}

fn prepare_setup() -> Result<(), String> {
    let manifest = PathBuf::from(
        std::env::var_os("CARGO_MANIFEST_DIR")
            .ok_or("native core adapter: CARGO_MANIFEST_DIR is missing")?,
    );
    let output = PathBuf::from(
        std::env::var_os("OUT_DIR").ok_or("native core adapter: OUT_DIR is missing")?,
    );
    let source_root = prepare_at(&manifest, &output)?;
    println!("cargo:rerun-if-changed=build-support.rs");
    println!("cargo:rerun-if-env-changed=CARGO_MANIFEST_DIR");
    // `source_root` 是 `native`（含 `app/src/hardware`），不是资源根。
    println!(
        "cargo:rustc-env=NANOSTAT_CORE_SOURCE_ROOT={}",
        display_path(&source_root)?
    );
    // 资源根是 `native/app`：原 Tauri crate 的 `CARGO_MANIFEST_DIR` 就在这一层，
    // `tools/PresentMon-…` 与 `lhm-bridge.exe` 都直接位于其下。适配代码里凡是
    // 原来用 `CARGO_MANIFEST_DIR` 拼资源的地方都必须换成这个值，差一级就找不到。
    let resource_root = source_root.join(RESOURCE_SUBDIR);
    if !resource_root.is_dir() {
        return Err(format!(
            "native core adapter: resource root {} is missing",
            display_path(&resource_root)?
        ));
    }
    println!(
        "cargo:rustc-env=NANOSTAT_CORE_RESOURCE_ROOT={}",
        display_path(&resource_root)?
    );
    println!(
        "cargo:rerun-if-changed={}",
        display_path(&source_root.join(SOURCE_MODULE))?
    );
    for (_, name) in MODULES {
        println!(
            "cargo:rerun-if-changed={}",
            display_path(&source_root.join(format!("src/hardware/{name}.rs")))?
        );
    }
    Ok(())
}

fn display_path(path: &Path) -> Result<&str, String> {
    let text = path
        .to_str()
        .ok_or("native core adapter: non-UTF-8 paths are unsupported")?;
    if text.contains(['\n', '\r']) {
        return Err("native core adapter: newline in build path is unsupported".into());
    }
    Ok(text)
}

fn read_source(path: &Path) -> Result<String, String> {
    let text = fs::read_to_string(path).map_err(|error| {
        format!(
            "native core adapter: cannot read {}: {error}",
            path.display()
        )
    })?;
    let text = text.replace("\r\n", "\n");
    if text.contains('\r') || text.starts_with('\u{feff}') {
        return Err(format!(
            "native core adapter: unexpected encoding in {}",
            path.display()
        ));
    }
    Ok(text)
}

fn prepare_at(manifest: &Path, output: &Path) -> Result<PathBuf, String> {
    let manifest = manifest.canonicalize().map_err(|error| {
        format!("native core adapter: cannot resolve prototype directory: {error}")
    })?;
    // The prototype lives at `<repo>/native-prototype`; the collector sources it
    // adapts at `<repo>/native/app/src/hardware`.
    let repository_root = manifest
        .parent()
        .ok_or("native core adapter: prototype directory has no parent")?;
    let source_root = repository_root
        .join(SOURCE_APP)
        .canonicalize()
        .map_err(|error| {
            format!(
                "native core adapter: read-only {SOURCE_APP}/ directory is missing: {error}"
            )
        })?;
    let hardware = source_root.join(SOURCE_HARDWARE);
    let original_module = read_source(&hardware.join("mod.rs"))?;
    let original_lhm = read_source(&hardware.join("lhm.rs"))?;
    let original_pm = read_source(&hardware.join("presentmon.rs"))?;

    // Validate every reused module before emitting any output. A new UI/framework import fails closed.
    for (_, name) in MODULES {
        if *name != "lhm" && *name != "presentmon" {
            reject_framework(&read_source(&hardware.join(format!("{name}.rs")))?, name)?;
        }
    }
    let adapted_lhm = adapt_lhm(&original_lhm)?;
    let adapted_pm = adapt_presentmon(&original_pm)?;
    let adapted_module = adapt_module(&original_module, &hardware, output)?;
    reject_framework(&adapted_module, "generated hardware module")?;

    fs::create_dir_all(output)
        .map_err(|error| format!("native core adapter: cannot create OUT_DIR: {error}"))?;
    // Automatic replacement is restricted to these three generated files in the caller's OUT_DIR.
    for (name, text) in [
        ("hardware_mod.rs", adapted_module),
        ("lhm_native.rs", adapted_lhm),
        ("presentmon_native.rs", adapted_pm),
    ] {
        fs::write(output.join(name), text).map_err(|error| {
            format!("native core adapter: cannot write OUT_DIR/{name}: {error}")
        })?;
    }
    Ok(source_root)
}

fn reject_framework(source: &str, label: &str) -> Result<(), String> {
    let lower = source.to_ascii_lowercase();
    for forbidden in ["tauri::", "tauri ::", "webview", "wry::"] {
        if lower.contains(forbidden) {
            return Err(format!("native core adapter: {label} still contains forbidden framework token {forbidden:?}; review the original source, refusing silent adaptation"));
        }
    }
    Ok(())
}

fn replace_exact(source: &mut String, old: &str, new: &str, label: &str) -> Result<(), String> {
    let count = source.match_indices(old).count();
    if count != 1 {
        return Err(format!("native core adapter: {label}: expected exactly one original block, found {count}; original source changed, review this adapter instead of guessing"));
    }
    *source = source.replacen(old, new, 1);
    Ok(())
}

fn declaration_block() -> String {
    MODULES
        .iter()
        .map(|(visibility, name)| {
            if visibility.is_empty() {
                format!("mod {name};\n")
            } else {
                format!("{visibility} mod {name};\n")
            }
        })
        .collect()
}

fn adapt_module(source: &str, hardware: &Path, output: &Path) -> Result<String, String> {
    let expected = declaration_block();
    let declarations: Vec<&str> = source
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("pub mod ") || line.starts_with("mod "))
        .collect();
    if declarations != expected.lines().collect::<Vec<_>>() {
        return Err("native core adapter: mod.rs module declarations changed; refusing to add/drop/reinterpret hardware modules".into());
    }
    let mut replacement = String::new();
    for (visibility, name) in MODULES {
        let path = match *name {
            "lhm" => output.join("lhm_native.rs"),
            "presentmon" => output.join("presentmon_native.rs"),
            _ => hardware.join(format!("{name}.rs")),
        };
        if !path.is_absolute() {
            return Err(format!(
                "native core adapter: module path is not absolute: {}",
                path.display()
            ));
        }
        // Debug string formatting emits an escaped Rust string literal, not a lossy raw path.
        replacement.push_str(&format!("#[path = {:?}]\n", display_path(&path)?));
        if !visibility.is_empty() {
            replacement.push_str(visibility);
            replacement.push(' ');
        }
        replacement.push_str(&format!("mod {name};\n"));
    }
    let mut body = source.to_owned();
    replace_exact(
        &mut body,
        &expected,
        &replacement,
        "mod.rs declaration block",
    )?;
    // A containing module permits the original //! documentation in an include! expansion.
    // Everything other than the module declarations (including all sampling bodies) is unchanged.
    Ok(format!("// Generated; do not edit. Original sampling functions are preserved.\nmod adapted_core {{\n{body}\n}}\npub use self::adapted_core::*;\n"))
}

const ORIGINAL_FIND_BRIDGE: &str = r#"/// 找到 bridge 可执行文件路径（优先打包后的 resources，其次开发目录）
fn find_bridge_path(app: &tauri::AppHandle) -> Option<PathBuf> {
    // 打包后：resources 保留相对结构（lhm-bridge/bin/.../lhm-bridge.exe）或扁平放置
    if let Ok(resource_dir) = app.path().resource_dir() {
        let candidates = [
            resource_dir.join("lhm-bridge/bin/Release/net8.0/win-x64/publish/lhm-bridge.exe"),
            resource_dir.join("lhm-bridge.exe"),
        ];
        for path in candidates {
            if path.exists() {
                return Some(path);
            }
        }
    }

    // 开发时：项目内 publish 产物
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("lhm-bridge/bin/Release/net8.0/win-x64/publish/lhm-bridge.exe");
    if dev.exists() {
        return Some(dev);
    }

    None
}

"#;

const ORIGINAL_ENSURE_BRIDGE: &str = r#"/// 启动 bridge 子进程（应用启动时调用一次；此后由 ensure_alive 在运行期自动重启崩溃的 bridge）
pub fn ensure_bridge(app: &tauri::AppHandle) {
    // 锁内只做状态判断与记录；spawn 必须在锁外执行
    // （spawn_bridge 内部会再次加锁；Mutex 不可重入，持锁调用会死锁主线程）
    let start_path = {
        let mut state = LHM_STATE.lock().unwrap();

        // 已在运行：无需重启
        if state.h_process != 0 {
            return;
        }
        // 防重启风暴：bridge 启动后 2 秒内不重复拉起（崩溃循环保护）
        if state
            .last_start
            .map(|t| t.elapsed() < Duration::from_secs(5))
            .unwrap_or(false)
        {
            return;
        }

        let Some(path) = find_bridge_path(app) else {
            // bridge 未打包，标记不可用（上层回退 WMI）
            return;
        };
        state.bridge_path = Some(path.clone());
        state.last_start = Some(Instant::now());
        Some(path)
    };

    if let Some(path) = start_path {
        spawn_bridge(path);
    }
}
"#;

const NATIVE_CONFIGURE_BRIDGE: &str = r#"/// The caller supplies a resource already resolved inside an explicitly trusted directory.
/// Success means our child was created, not that a sensor/driver has produced a valid sample.
pub fn configure_with_path(path: &Path) -> Result<(), String> {
    let _lifecycle = LHM_LIFECYCLE.lock().unwrap_or_else(|poison| poison.into_inner());
    let path = path.canonicalize().map_err(|_| "LHM bridge 资源不可读".to_string())?;
    if !path.is_file() {
        return Err("LHM bridge 资源不是文件".into());
    }
    {
        let mut state = LHM_STATE.lock().unwrap_or_else(|poison| poison.into_inner());
        if state.shutdown {
            return Err("LHM bridge 已关闭，拒绝重新启动".into());
        }
        if state.h_process != 0 || state.reader.is_some() {
            return Err("LHM bridge 已配置或旧实例清理尚未确认".into());
        }
        state.bridge_path = Some(path.clone());
        state.last_start = Some(Instant::now());
        state.last_error = None;
    }
    let result = spawn_bridge(path);
    if let Err(error) = &result {
        let mut state = LHM_STATE.lock().unwrap_or_else(|poison| poison.into_inner());
        state.last_error = Some(error.clone());
        state.bridge_path = None;
    }
    result
}
"#;

const ORIGINAL_ENSURE_ALIVE: &str = r#"pub fn ensure_alive() {
    let Ok(mut st) = LHM_STATE.lock() else { return };
    if st.h_process != 0 || st.bridge_path.is_none() {
        return;
    }
    // 防重启风暴：2 秒内不重复拉起
    if st
        .last_start
        .map(|t| t.elapsed() < Duration::from_secs(2))
        .unwrap_or(false)
    {
        return;
    }
    st.last_start = Some(Instant::now());
    let path = st.bridge_path.clone().unwrap();
    std::mem::drop(st);
    spawn_bridge(path);
}
"#;

const NATIVE_ENSURE_ALIVE: &str = r#"pub fn ensure_alive() {
    let _lifecycle = LHM_LIFECYCLE.lock().unwrap_or_else(|poison| poison.into_inner());
    let should_retire = {
        let state = LHM_STATE.lock().unwrap_or_else(|poison| poison.into_inner());
        if state.shutdown {
            return;
        }
        state.reader_finished || (state.h_process != 0 && unsafe {
            windows::Win32::System::Threading::WaitForSingleObject(
                HANDLE(state.h_process as *mut _), 0,
            ) == windows::Win32::Foundation::WAIT_OBJECT_0
        })
    };
    if should_retire {
        if let Err(error) = release_owned_bridge() {
            let mut state = LHM_STATE.lock().unwrap_or_else(|poison| poison.into_inner());
            state.last_error = Some(error);
            state.bridge_path = None; // fail closed: never overlap an unconfirmed old child
            return;
        }
    }
    let mut st = LHM_STATE.lock().unwrap_or_else(|poison| poison.into_inner());
    if st.shutdown || st.h_process != 0 || st.reader.is_some() || st.bridge_path.is_none() {
        return;
    }
    // Same restart backoff as the original collector.
    if st.last_start.map(|t| t.elapsed() < Duration::from_secs(2)).unwrap_or(false) {
        return;
    }
    st.last_start = Some(Instant::now());
    let path = st.bridge_path.clone().unwrap();
    drop(st);
    if let Err(error) = spawn_bridge(path) {
        LHM_STATE.lock().unwrap_or_else(|poison| poison.into_inner()).last_error = Some(error);
    }
}
"#;

fn adapt_lhm(source: &str) -> Result<String, String> {
    let mut text = source.to_owned();
    replace_exact(
        &mut text,
        "use tauri::Manager;\n",
        "",
        "lhm.rs Tauri import",
    )?;
    replace_exact(
        &mut text,
        "use std::path::PathBuf;",
        "use std::path::{Path, PathBuf};",
        "lhm.rs Path import",
    )?;
    replace_exact(
        &mut text,
        "use std::os::windows::io::FromRawHandle;",
        "use std::os::windows::io::{AsRawHandle, FromRawHandle};",
        "lhm.rs handle imports",
    )?;
    replace_exact(
        &mut text,
        ORIGINAL_FIND_BRIDGE,
        "",
        "lhm.rs resource locator",
    )?;
    replace_exact(
        &mut text,
        ORIGINAL_ENSURE_BRIDGE,
        NATIVE_CONFIGURE_BRIDGE,
        "lhm.rs resource initialization",
    )?;
    replace_exact(
        &mut text,
        ORIGINAL_ENSURE_ALIVE,
        NATIVE_ENSURE_ALIVE,
        "lhm.rs restart lifecycle",
    )?;
    replace_exact(&mut text, "    last_start: Option<Instant>,\n", "    last_start: Option<Instant>,\n    generation: u64,\n    shutdown: bool,\n    reader_finished: bool,\n    reader: Option<std::thread::JoinHandle<()>>,\n    h_job: isize,\n    last_error: Option<String>,\n", "lhm.rs owned lifecycle state")?;
    replace_exact(&mut text, "            last_start: None,\n", "            last_start: None,\n            generation: 0,\n            shutdown: false,\n            reader_finished: false,\n            reader: None,\n            h_job: 0,\n            last_error: None,\n", "lhm.rs lifecycle defaults")?;
    replace_exact(
        &mut text,
        "fn spawn_bridge(path: PathBuf) {",
        "fn spawn_bridge(path: PathBuf) -> Result<(), String> {",
        "lhm.rs spawn result",
    )?;
    replace_exact(&mut text, "    unsafe {\n        let mut stdout_r = HANDLE::default();", "    unsafe {\n        let mut job = create_bridge_job()?;\n        let mut stdout_r = HANDLE::default();", "lhm.rs kill-on-close job creation")?;
    replace_exact(&mut text, "        {\n            return;\n        }\n        if CreatePipe(", "        {\n            return Err(\"LHM stdout 管道创建失败\".into());\n        }\n        if CreatePipe(", "lhm.rs stdout pipe failure")?;
    replace_exact(&mut text, "            let _ = CloseHandle(stdout_w);\n            return;\n        }\n        // 句柄继承精确控制", "            let _ = CloseHandle(stdout_w);\n            return Err(\"LHM stdin 管道创建失败\".into());\n        }\n        // 句柄继承精确控制", "lhm.rs stdin pipe failure")?;
    replace_exact(
        &mut text,
        r#"        let _ = SetHandleInformation(stdout_r, HANDLE_FLAG_INHERIT.0, HANDLE_FLAGS(0));
        let _ = SetHandleInformation(stdout_w, HANDLE_FLAG_INHERIT.0, HANDLE_FLAG_INHERIT);
        let _ = SetHandleInformation(stdin_r, HANDLE_FLAG_INHERIT.0, HANDLE_FLAG_INHERIT);
        let _ = SetHandleInformation(stdin_w, HANDLE_FLAG_INHERIT.0, HANDLE_FLAGS(0));"#,
        r#"        if SetHandleInformation(stdout_r, HANDLE_FLAG_INHERIT.0, HANDLE_FLAGS(0)).is_err()
            || SetHandleInformation(stdout_w, HANDLE_FLAG_INHERIT.0, HANDLE_FLAG_INHERIT).is_err()
            || SetHandleInformation(stdin_r, HANDLE_FLAG_INHERIT.0, HANDLE_FLAG_INHERIT).is_err()
            || SetHandleInformation(stdin_w, HANDLE_FLAG_INHERIT.0, HANDLE_FLAGS(0)).is_err()
        {
            let _ = CloseHandle(stdout_r);
            let _ = CloseHandle(stdout_w);
            let _ = CloseHandle(stdin_r);
            let _ = CloseHandle(stdin_w);
            return Err("LHM 无法设置管道继承权限".into());
        }"#,
        "lhm.rs fail-closed handle inheritance",
    )?;
    replace_exact(
        &mut text,
        r#"        let mut si = STARTUPINFOW::default();
        si.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
        si.dwFlags = STARTF_USESTDHANDLES;
        si.hStdInput = stdin_r;
        si.hStdOutput = stdout_w;
        si.hStdError = stdout_w;"#,
        r#"        // Restrict inheritance to our two pipe endpoints; concurrent PM handles
        // must not be inherited by this long-lived bridge.
        let inherited_handles = [stdin_r, stdout_w];
        let attributes = match BridgeAttributeList::new(&inherited_handles) {
            Ok(attributes) => attributes,
            Err(error) => {
                let _ = CloseHandle(stdout_r);
                let _ = CloseHandle(stdout_w);
                let _ = CloseHandle(stdin_r);
                let _ = CloseHandle(stdin_w);
                return Err(error);
            }
        };
        let mut si = windows::Win32::System::Threading::STARTUPINFOEXW::default();
        si.StartupInfo.cb = std::mem::size_of::<windows::Win32::System::Threading::STARTUPINFOEXW>() as u32;
        si.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        si.StartupInfo.hStdInput = stdin_r;
        si.StartupInfo.hStdOutput = stdout_w;
        si.StartupInfo.hStdError = stdout_w;
        si.lpAttributeList = attributes.list;"#,
        "lhm.rs explicit handle-list startup",
    )?;
    replace_exact(
        &mut text,
        "            &si,\n            &mut pi,",
        "            &si.StartupInfo,\n            &mut pi,",
        "lhm.rs extended startup info pointer",
    )?;
    replace_exact(&mut text, "            PROCESS_CREATION_FLAGS(CREATE_NO_WINDOW.0),", "            PROCESS_CREATION_FLAGS(CREATE_NO_WINDOW.0 | windows::Win32::System::Threading::CREATE_SUSPENDED.0 | windows::Win32::System::Threading::EXTENDED_STARTUPINFO_PRESENT.0),", "lhm.rs suspended extended startup before child execution")?;
    replace_exact(&mut text, "            let _ = CloseHandle(stdin_w);\n            return;\n        }\n        // 子进程持有继承副本", "            let _ = CloseHandle(stdin_w);\n            return Err(\"LHM bridge 子进程创建失败（资源/权限不可用）\".into());\n        }\n        // 子进程持有继承副本", "lhm.rs process creation failure")?;
    replace_exact(&mut text, "        // 子进程持有继承副本；父进程关闭 stdout 写端（避免读端 EOF 永不到来），", "        drop(attributes);\n        // 子进程持有继承副本；父进程关闭 stdout 写端（避免读端 EOF 永不到来），", "lhm.rs release startup attributes before closing parent handles")?;
    replace_exact(
        &mut text,
        r#"        let _ = CloseHandle(pi.hThread);

        let file = std::fs::File::from_raw_handle(stdout_r.0 as *mut _);
        if let Ok(mut st) = LHM_STATE.lock() {
            st.h_process = pi.hProcess.0 as isize;
            st.h_stdin_write = stdin_w.0 as isize;
            // 清空旧快照：新 bridge 首帧到达前 OSD 显示 --，不残留重启前的旧值
            st.snapshot = None;
        }

        // 后台线程持续读取并解析 JSON Lines
        std::thread::spawn(move || {"#,
        r#"        let file = std::fs::File::from_raw_handle(stdout_r.0 as *mut _);
        let generation = {
            let mut st = LHM_STATE.lock().unwrap_or_else(|poison| poison.into_inner());
            st.h_process = pi.hProcess.0 as isize;
            st.h_stdin_write = stdin_w.0 as isize;
            st.h_job = job.take().0 as isize;
            st.generation = st.generation.wrapping_add(1);
            st.reader_finished = false;
            // New child's startup grace must not inherit the previous child's stale timestamp.
            st.last_update = Instant::now();
            st.snapshot = None;
            st.generation
        };
        // Child is still suspended: establish ownership/Job before executing its first instruction.
        let job_handle = LHM_STATE.lock().unwrap_or_else(|poison| poison.into_inner()).h_job;
        let assigned = windows::Win32::System::JobObjects::AssignProcessToJobObject(
            HANDLE(job_handle as *mut _), pi.hProcess,
        ).is_ok();
        let resumed = assigned
            && windows::Win32::System::Threading::ResumeThread(pi.hThread) != u32::MAX;
        let _ = CloseHandle(pi.hThread);
        if !resumed {
            let cleanup = release_owned_bridge();
            return Err(cleanup.err().unwrap_or_else(|| "LHM bridge Job 绑定或恢复失败，已清理本实例子进程".into()));
        }

        // Original JSON parsing/valid-temperature freshness rules are retained.
        let reader = std::thread::Builder::new().name("nanostat-lhm".into()).spawn(move || {"#,
        "lhm.rs child ownership and reader creation",
    )?;
    replace_exact(
        &mut text,
        r#"                    if let Ok(mut state) = LHM_STATE.lock() {
                        state.driver_missing = true;"#,
        r#"                    if let Ok(mut state) = LHM_STATE.lock() {
                        if !snapshot_belongs_to(&state, generation) { break; }
                        state.driver_missing = true;"#,
        "lhm.rs driver marker generation",
    )?;
    replace_exact(
        &mut text,
        r#"                if let Ok(mut state) = LHM_STATE.lock() {
                    state.snapshot = Some(snap);"#,
        r#"                if let Ok(mut state) = LHM_STATE.lock() {
                    if !snapshot_belongs_to(&state, generation) { break; }
                    state.snapshot = Some(snap);"#,
        "lhm.rs sensor generation",
    )?;
    replace_exact(
        &mut text,
        r#"            // stdout 关闭 = bridge 退出（由 ensure_alive 下次轮询时自动重启）
            if let Ok(mut state) = LHM_STATE.lock() {
                state.h_process = 0;
            }
        });
    }
}"#,
        r#"            // Retain our process/stdin handles until bounded retirement confirms exit.
            if let Ok(mut state) = LHM_STATE.lock() {
                if state.generation == generation { state.reader_finished = true; }
            }
        });
        match reader {
            Ok(reader) => {
                LHM_STATE.lock().unwrap_or_else(|poison| poison.into_inner()).reader = Some(reader);
                Ok(())
            }
            Err(_) => {
                let cleanup = release_owned_bridge();
                Err(cleanup.err().unwrap_or_else(|| "LHM JSON 读取线程启动失败，已清理本实例子进程".into()))
            }
        }
    }
}"#,
        "lhm.rs reader completion ownership",
    )?;
    replace_exact(&mut text, "pub fn get_cpu_temp() -> Option<f32> {\n    let mut state = LHM_STATE.lock().unwrap();", "pub fn get_cpu_temp() -> Option<f32> {\n    let _lifecycle = LHM_LIFECYCLE.lock().unwrap_or_else(|poison| poison.into_inner());\n    let mut state = LHM_STATE.lock().unwrap();", "lhm.rs stale retirement serialization")?;
    replace_exact(
        &mut text,
        r#"            unsafe {
                let _ = windows::Win32::System::Threading::TerminateProcess(
                    HANDLE(state.h_process as *mut _),
                    1,
                );
                let _ = windows::Win32::Foundation::CloseHandle(HANDLE(state.h_process as *mut _));
            }
            state.h_process = 0;
            state.snapshot = None;"#,
        r#"            state.snapshot = None;
            drop(state);
            if let Err(error) = release_owned_bridge() {
                let mut state = LHM_STATE.lock().unwrap_or_else(|poison| poison.into_inner());
                state.last_error = Some(error);
                state.bridge_path = None;
            }
            return None;"#,
        "lhm.rs stale child handle cleanup",
    )?;
    text.push_str(LHM_LIFECYCLE_SUPPORT);
    reject_framework(&text, "lhm.rs adapted")?;
    Ok(text)
}

const LHM_LIFECYCLE_SUPPORT: &str = r###"

// Native adapter lifecycle only. No process-name enumeration, PID reopening, driver install, or UAC.
static LHM_LIFECYCLE: Lazy<Mutex<()>> = Lazy::new(|| Mutex::new(()));
const BRIDGE_EOF_GRACE_MS: u32 = 1500;
const BRIDGE_FORCE_GRACE_MS: u32 = 2000;
const BRIDGE_READER_GRACE_MS: u64 = 500;

fn snapshot_belongs_to(state: &LhmState, generation: u64) -> bool {
    !state.shutdown && state.h_process != 0 && state.generation == generation
}

/// Attribute storage and the caller-owned HANDLE array outlive CreateProcessW.
struct BridgeAttributeList<'a> {
    list: windows::Win32::System::Threading::LPPROC_THREAD_ATTRIBUTE_LIST,
    _storage: Vec<usize>,
    initialized: bool,
    _handles: std::marker::PhantomData<&'a [HANDLE]>,
}
impl<'a> BridgeAttributeList<'a> {
    fn new(handles: &'a [HANDLE]) -> Result<Self, String> {
        use windows::Win32::System::Threading::{
            InitializeProcThreadAttributeList, UpdateProcThreadAttribute,
            LPPROC_THREAD_ATTRIBUTE_LIST, PROC_THREAD_ATTRIBUTE_HANDLE_LIST,
        };
        unsafe {
            let mut bytes = 0usize;
            let probe = InitializeProcThreadAttributeList(None, 1, None, &mut bytes);
            if probe.is_ok() || windows::Win32::Foundation::GetLastError().0 != 122
                || bytes == 0 || bytes > 1_048_576
            {
                return Err("LHM 无法查询进程属性列表大小".into());
            }
            let word = std::mem::size_of::<usize>();
            let count = bytes.checked_add(word - 1).ok_or("LHM 属性列表大小溢出")? / word;
            let mut result = Self {
                list: LPPROC_THREAD_ATTRIBUTE_LIST(std::ptr::null_mut()),
                _storage: vec![0usize; count], initialized: false,
                _handles: std::marker::PhantomData,
            };
            result.list = LPPROC_THREAD_ATTRIBUTE_LIST(result._storage.as_mut_ptr().cast());
            InitializeProcThreadAttributeList(Some(result.list), 1, None, &mut bytes)
                .map_err(|_| "LHM 进程属性列表初始化失败".to_string())?;
            result.initialized = true;
            UpdateProcThreadAttribute(result.list, 0, PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
                Some(handles.as_ptr().cast()), std::mem::size_of_val(handles), None, None)
                .map_err(|_| "LHM 自有管道句柄白名单设置失败".to_string())?;
            Ok(result)
        }
    }
}
impl Drop for BridgeAttributeList<'_> {
    fn drop(&mut self) {
        if self.initialized {
            unsafe { windows::Win32::System::Threading::DeleteProcThreadAttributeList(self.list); }
        }
    }
}

struct BridgeJob(HANDLE);
impl BridgeJob {
    fn take(&mut self) -> HANDLE { std::mem::replace(&mut self.0, HANDLE::default()) }
}
impl Drop for BridgeJob {
    fn drop(&mut self) {
        if !self.0.is_invalid() { unsafe { let _ = CloseHandle(self.0); } }
    }
}

fn create_bridge_job() -> Result<BridgeJob, String> {
    use windows::Win32::System::JobObjects::{
        CreateJobObjectW, SetInformationJobObject, JobObjectExtendedLimitInformation,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    unsafe {
        let job = BridgeJob(CreateJobObjectW(None, PCWSTR::null())
            .map_err(|_| "LHM bridge Job 创建失败".to_string())?);
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        SetInformationJobObject(job.0, JobObjectExtendedLimitInformation,
            &limits as *const _ as *const _, std::mem::size_of_val(&limits) as u32)
            .map_err(|_| "LHM bridge Job 设置失败".to_string())?;
        Ok(job)
    }
}

/// Called only while LHM_LIFECYCLE is locked. Handles originate exclusively in our CreateProcessW.
fn release_owned_bridge() -> Result<(), String> {
    let (process, stdin, job, reader) = {
        let mut state = LHM_STATE.lock().unwrap_or_else(|poison| poison.into_inner());
        state.generation = state.generation.wrapping_add(1); // invalidate old reader before dropping lock
        state.snapshot = None;
        state.reader_finished = false;
        (std::mem::take(&mut state.h_process), std::mem::take(&mut state.h_stdin_write),
            std::mem::take(&mut state.h_job), state.reader.take())
    };
    let mut errors = Vec::new();
    let mut exited = process == 0;
    unsafe {
        // EOF first: a healthy bridge exits on stdin closure without being terminated.
        if stdin != 0 && CloseHandle(HANDLE(stdin as *mut _)).is_err() {
            errors.push("LHM 本实例 stdin 句柄关闭失败");
        }
        if process != 0 {
            exited = windows::Win32::System::Threading::WaitForSingleObject(
                HANDLE(process as *mut _), BRIDGE_EOF_GRACE_MS,
            ) == windows::Win32::Foundation::WAIT_OBJECT_0;
            if !exited {
                let _ = windows::Win32::System::Threading::TerminateProcess(HANDLE(process as *mut _), 1);
            }
        }
        // Job close kills only our assigned child/descendants, including after parent failure.
        if job != 0 && CloseHandle(HANDLE(job as *mut _)).is_err() {
            errors.push("LHM 本实例 Job 句柄关闭失败");
        }
        if process != 0 && !exited {
            exited = windows::Win32::System::Threading::WaitForSingleObject(
                HANDLE(process as *mut _), BRIDGE_FORCE_GRACE_MS,
            ) == windows::Win32::Foundation::WAIT_OBJECT_0;
        }
        if process != 0 {
            if exited {
                if CloseHandle(HANDLE(process as *mut _)).is_err() {
                    errors.push("LHM 本实例进程句柄关闭失败");
                }
            } else {
                // Keep the still-owned handle for another shutdown attempt, never allow overlap.
                let mut state = LHM_STATE.lock().unwrap_or_else(|poison| poison.into_inner());
                state.h_process = process;
                state.bridge_path = None;
                errors.push("LHM 本实例子进程在有界等待内退出未确认");
            }
        }
    }
    if let Some(reader) = reader {
        let deadline = Instant::now() + Duration::from_millis(BRIDGE_READER_GRACE_MS);
        while !reader.is_finished() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        if !reader.is_finished() {
            // Interrupt only this reader's own synchronous pipe operation; File remains its owner.
            unsafe {
                let _ = windows::Win32::System::IO::CancelSynchronousIo(HANDLE(reader.as_raw_handle()));
            }
            let deadline = Instant::now() + Duration::from_millis(BRIDGE_READER_GRACE_MS);
            while !reader.is_finished() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        if reader.is_finished() {
            if reader.join().is_err() { errors.push("LHM 本实例 JSON 读取线程异常退出"); }
        } else {
            LHM_STATE.lock().unwrap_or_else(|poison| poison.into_inner()).reader = Some(reader);
            errors.push("LHM 本实例管道读取线程退出未确认");
        }
    }
    if errors.is_empty() { Ok(()) } else { Err(errors.join("；")) }
}

/// Irreversible, idempotent per-process shutdown. Does not inspect/reap another NanoStat instance.
pub fn shutdown() -> Result<(), String> {
    let _lifecycle = LHM_LIFECYCLE.lock().unwrap_or_else(|poison| poison.into_inner());
    {
        let mut state = LHM_STATE.lock().unwrap_or_else(|poison| poison.into_inner());
        state.shutdown = true;
        state.bridge_path = None; // ensure_alive must never resurrect a shutdown child
    }
    release_owned_bridge()
}

pub fn last_error() -> Option<String> {
    LHM_STATE.lock().unwrap_or_else(|poison| poison.into_inner()).last_error.clone()
}

#[cfg(test)]
mod native_lifecycle_tests {
    use super::*;
    #[test]
    fn obsolete_and_shutdown_readers_cannot_publish() {
        let mut state = LhmState::new();
        state.h_process = 1; // in-memory ownership model only: no OS handle operation
        state.generation = 42;
        assert!(snapshot_belongs_to(&state, 42));
        assert!(!snapshot_belongs_to(&state, 41));
        state.shutdown = true;
        assert!(!snapshot_belongs_to(&state, 42));
        state.shutdown = false;
        state.h_process = 0;
        assert!(!snapshot_belongs_to(&state, 42));
    }
    #[test]
    fn original_optional_sensor_and_driver_json_contract_is_retained() {
        let snap: TempSnapshot = serde_json::from_str(r##"{"cpu_temp":55.2,"cpu_power":20.1,"igpu_power":null,"unknown":42}"##).unwrap();
        assert_eq!(snap.cpu_temp, Some(55.2));
        assert_eq!(snap.cpu_power, Some(20.1));
        assert_eq!(snap.igpu_power, None);
        assert_eq!(snap.gpu_temp, None);
        let missing: TempSnapshot = serde_json::from_str(r##"{"error":"PAWNIO_NOT_INSTALLED"}"##).unwrap();
        assert_eq!(missing.error.as_deref(), Some("PAWNIO_NOT_INSTALLED"));
    }
    #[test]
    fn cleanup_waits_have_an_explicit_upper_bound() {
        assert!(u64::from(BRIDGE_EOF_GRACE_MS + BRIDGE_FORCE_GRACE_MS)
            + 2 * BRIDGE_READER_GRACE_MS <= 4500);
    }
}
"###;

const ORIGINAL_PM_CONFIGURE: &str = r#"/// 先找安装资源，再找开发资产；不搜索任意 PATH 可执行文件。
pub fn configure(app: &tauri::AppHandle) {
    let mut candidates = Vec::new();
    if let Ok(dir) = app.path().resource_dir() {
        candidates.push(dir.join("tools").join(TOOL_NAME));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("tools").join(TOOL_NAME));
        }
    }
    candidates.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tools")
            .join(TOOL_NAME),
    );
    let result = candidates
        .iter()
        .find(|path| path.is_file())
        .map(|path| configure_with_path(path));
    if result.is_none() {
        let _ = configure_with_path(Path::new("presentmon-resource-missing"));
    }
}

"#;

fn adapt_presentmon(source: &str) -> Result<String, String> {
    let mut text = source.to_owned();
    replace_exact(
        &mut text,
        "use tauri::Manager;\n",
        "",
        "presentmon.rs Tauri import",
    )?;
    replace_exact(
        &mut text,
        ORIGINAL_PM_CONFIGURE,
        "",
        "presentmon.rs resource locator",
    )?;
    replace_exact(
        &mut text,
        "pub fn shutdown() {",
        "pub fn shutdown() -> Result<(), String> {",
        "presentmon.rs checked shutdown",
    )?;
    replace_exact(
        &mut text,
        r#"    if WORKER_STARTED.load(Ordering::SeqCst) && !state.worker_finished {
        eprintln!("PresentMon 控制器退出未在五秒内确认；不能称为清理成功");
    }
}"#,
        r#"    if WORKER_STARTED.load(Ordering::SeqCst) && !state.worker_finished {
        return Err("PresentMon 控制器退出未在五秒内确认；不能称为清理成功".into());
    }
    if state.cleanup_blocked {
        return Err(state.error.clone().unwrap_or_else(|| "PresentMon 本实例 ETW 清理未确认".into()));
    }
    Ok(())
}"#,
        "presentmon.rs cleanup confirmation result",
    )?;
    // Only an original cfg(test) resource test remains after removing the locator.
    // 原测试用 `CARGO_MANIFEST_DIR`（= 原 crate 根，即 `native/app`）拼 `tools/…`；
    // 换成资源根，不能用 `NANOSTAT_CORE_SOURCE_ROOT`（那是 `native`，差一级）。
    replace_exact(
        &mut text,
        "PathBuf::from(env!(\"CARGO_MANIFEST_DIR\"))",
        "PathBuf::from(env!(\"NANOSTAT_CORE_RESOURCE_ROOT\"))",
        "presentmon.rs read-only test resource root",
    )?;
    reject_framework(&text, "presentmon.rs adapted")?;
    Ok(text)
}


