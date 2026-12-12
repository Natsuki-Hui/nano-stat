#[path = "build-support.rs"]
mod hardware_build;

use std::path::PathBuf;
use std::process::Command;

fn main() {
    hardware_build::prepare().expect("failed to adapt NanoStat hardware sources");
    slint_build::compile("ui/main.slint").expect("failed to compile native UI");
    embed_windows_resources();
}

/// 把图标和版本信息编进 exe。
///
/// 运行时窗口图标由 `ui/main.slint` 的 `Window.icon` 负责，但资源管理器和文件属性
/// 读的是 PE 里的 RT_GROUP_ICON 资源，只能在链接阶段写入。这里用 Windows SDK 的
/// rc.exe 把 assets/app.rc 编译成 .res，再通过 `cargo:rustc-link-arg-bins` 作为
/// 链接输入交给 link.exe（MSVC 的 link.exe 直接接受 .res）。
///
/// 找不到 rc.exe 时只告警不中断：没有 SDK 的机器仍然应该能构建出可运行的二进制，
/// 只是 exe 文件图标退回系统默认。是否真的编进去了由打包前的校验脚本检查。
fn embed_windows_resources() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let rc_file = manifest.join("assets").join("app.rc");
    let icon = manifest.join("assets").join("app.ico");
    let app_manifest = manifest.join("assets").join("app.manifest");
    println!("cargo:rerun-if-changed={}", rc_file.display());
    println!("cargo:rerun-if-changed={}", icon.display());
    println!("cargo:rerun-if-changed={}", app_manifest.display());
    if !rc_file.is_file() || !icon.is_file() {
        println!("cargo:warning=缺少 assets/app.rc 或 assets/app.ico，exe 图标将缺失");
        return;
    }
    let Some(rc_exe) = find_rc() else {
        println!("cargo:warning=未找到 Windows SDK 的 rc.exe，exe 图标将缺失");
        return;
    };
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let res = out_dir.join("nanostat.res");
    let status = Command::new(&rc_exe)
        .arg("/nologo")
        .arg(format!("/fo{}", res.display()))
        .arg(&rc_file)
        .current_dir(manifest.join("assets"))
        .status();
    match status {
        Ok(s) if s.success() => {
            println!("cargo:rustc-link-arg-bins={}", res.display());
        }
        Ok(s) => println!("cargo:warning=rc.exe 退出码 {s}，exe 图标将缺失"),
        Err(e) => println!("cargo:warning=无法执行 rc.exe（{e}），exe 图标将缺失"),
    }
}

/// 在 Windows Kits 下找版本号最高的 x64 rc.exe。
///
/// 不读 `WindowsSdkDir` 环境变量：那个变量只在开发者命令提示符里存在，普通的
/// `cargo build` 看不到它，但 SDK 的目录布局是稳定的。
fn find_rc() -> Option<PathBuf> {
    let kits = std::env::var("ProgramFiles(x86)")
        .ok()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Program Files (x86)"))
        .join("Windows Kits")
        .join("10")
        .join("bin");
    let mut best: Option<(Vec<u32>, PathBuf)> = None;
    for entry in std::fs::read_dir(&kits).ok()?.flatten() {
        let candidate = entry.path().join("x64").join("rc.exe");
        if !candidate.is_file() {
            continue;
        }
        let version: Vec<u32> = entry
            .file_name()
            .to_string_lossy()
            .split('.')
            .map(|part| part.parse::<u32>().unwrap_or(0))
            .collect();
        if best.as_ref().is_none_or(|(current, _)| &version > current) {
            best = Some((version, candidate));
        }
    }
    best.map(|(_, path)| path).or_else(|| {
        // 少数机器把 SDK 装在别处，退一步用 PATH 上的 rc.exe。
        which("rc.exe")
    })
}

fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|candidate: &PathBuf| candidate.is_file())
}
