//! Windows resources are mandatory: the manifest carries elevation and DPI policy.
//! All rendered resources are written only to OUT_DIR, never back into source assets.
use std::path::{Path, PathBuf};
use std::process::Command;

fn version_parts(version: &str) -> Result<[u16; 4], String> {
    let parts: Vec<_> = version.split('.').collect();
    if parts.len() != 3 {
        return Err("Windows resource version requires three numeric Cargo components".into());
    }
    let mut result = [0; 4];
    for (index, part) in parts.iter().enumerate() {
        if part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err("Windows resource version must contain only numeric components".into());
        }
        result[index] = part
            .parse()
            .map_err(|_| "Windows resource version component exceeds u16")?;
    }
    Ok(result)
}

fn replace_count(text: &str, token: &str, count: usize, value: &str) -> Result<String, String> {
    let found = text.matches(token).count();
    if found != count {
        return Err(format!(
            "resource template {token}: expected {count}, found {found}"
        ));
    }
    Ok(text.replace(token, value))
}

fn render(rc: &str, manifest: &str, version: &str) -> Result<(String, String), String> {
    let parts = version_parts(version)?;
    let dotted = parts
        .iter()
        .map(u16::to_string)
        .collect::<Vec<_>>()
        .join(".");
    let tuple = parts
        .iter()
        .map(u16::to_string)
        .collect::<Vec<_>>()
        .join(",");
    if !manifest.contains("level=\"requireAdministrator\"") || !manifest.contains(">PerMonitorV2<")
    {
        return Err("resource manifest must retain requireAdministrator and PerMonitorV2".into());
    }
    for declaration in [
        "1 ICON \"app.ico\"",
        "1 24 \"app.manifest\"",
        "1 VERSIONINFO",
    ] {
        if rc.lines().filter(|line| line.trim() == declaration).count() != 1 {
            return Err(format!(
                "mandatory RC declaration missing or duplicated: {declaration}"
            ));
        }
    }
    let rc = replace_count(rc, "@VERSION_TUPLE@", 2, &tuple)?;
    let rc = replace_count(&rc, "@VERSION@", 2, &dotted)?;
    let manifest = replace_count(manifest, "@VERSION@", 1, &dotted)?;
    Ok((rc, manifest))
}

fn sdk_rc(kits: &Path) -> Option<PathBuf> {
    // Missing/inaccessible Kits must not short-circuit the separate PATH fallback.
    let entries = std::fs::read_dir(kits).ok()?;
    entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path().join("x64").join("rc.exe");
            if !path.is_file() {
                return None;
            }
            let version: Option<Vec<u32>> = entry
                .file_name()
                .to_string_lossy()
                .split('.')
                .map(|part| part.parse().ok())
                .collect();
            version.map(|version| (version, path))
        })
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, path)| path)
}

fn find_rc(kits: &Path, path: Option<&std::ffi::OsStr>) -> Option<PathBuf> {
    sdk_rc(kits).or_else(|| {
        path.and_then(|path| {
            std::env::split_paths(path)
                .map(|dir| dir.join("rc.exe"))
                .find(|candidate| candidate.is_file())
        })
    })
}

pub fn embed() -> Result<(), String> {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return Ok(());
    }
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return Err(
            "Windows builds require MSVC to embed the mandatory manifest and resources".into(),
        );
    }
    let root =
        PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").ok_or("CARGO_MANIFEST_DIR missing")?);
    let out = PathBuf::from(std::env::var_os("OUT_DIR").ok_or("OUT_DIR missing")?);
    let assets = root.join("assets");
    for name in ["app.rc", "app.ico", "app.manifest"] {
        let file = assets.join(name);
        println!("cargo:rerun-if-changed={}", file.display());
        if !file.is_file() {
            return Err(format!(
                "mandatory Windows resource missing: {}",
                file.display()
            ));
        }
    }
    for name in ["PATH", "ProgramFiles(x86)"] {
        println!("cargo:rerun-if-env-changed={name}");
    }
    println!("cargo:rerun-if-changed=windows_resources.rs");
    let read = |name| {
        std::fs::read_to_string(assets.join(name))
            .map_err(|error| format!("resource {name}: {error}"))
    };
    let (rc, manifest) = render(
        &read("app.rc")?,
        &read("app.manifest")?,
        &std::env::var("CARGO_PKG_VERSION").map_err(|error| error.to_string())?,
    )?;
    let kits = PathBuf::from(
        std::env::var_os("ProgramFiles(x86)").unwrap_or_else(|| r"C:\Program Files (x86)".into()),
    )
    .join("Windows Kits/10/bin");
    let rc_exe = find_rc(&kits, std::env::var_os("PATH").as_deref()).ok_or(
        "Windows SDK rc.exe not found; refusing executable without elevation/DPI resources",
    )?;
    std::fs::write(out.join("app.rc"), rc).map_err(|error| error.to_string())?;
    std::fs::write(out.join("app.manifest"), manifest).map_err(|error| error.to_string())?;
    std::fs::copy(assets.join("app.ico"), out.join("app.ico"))
        .map_err(|error| error.to_string())?;
    let res = out.join("nanostat.res");
    let status = Command::new(rc_exe)
        .arg("/nologo")
        .arg(format!("/fo{}", res.display()))
        .arg(out.join("app.rc"))
        .current_dir(&out)
        .status()
        .map_err(|error| format!("rc.exe: {error}"))?;
    if !status.success() || !res.is_file() {
        return Err(format!("mandatory Windows resources failed: {status}"));
    }
    println!("cargo:rustc-link-arg-bins={}", res.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cargo_version_is_rendered_into_actual_templates() {
        let (rc, manifest) = render(
            include_str!("assets/app.rc"),
            include_str!("assets/app.manifest"),
            "1.5.0",
        )
        .unwrap();
        assert_eq!(rc.matches("VERSION 1,5,0,0").count(), 2);
        assert_eq!(rc.matches("1.5.0.0").count(), 2);
        assert!(manifest.contains("version=\"1.5.0.0\""));
        assert!(!rc.contains('@') && !manifest.contains('@'));
        assert!(manifest.contains("requireAdministrator") && manifest.contains("PerMonitorV2"));
    }

    #[test]
    fn invalid_version_or_missing_policy_is_rejected() {
        for version in ["1.5", "1.5.0.0", "1.5.0-beta", "65536.0.0", "-1.0.0"] {
            assert!(version_parts(version).is_err());
        }
        let rc = include_str!("assets/app.rc");
        let manifest = include_str!("assets/app.manifest");
        assert!(render(
            rc,
            &manifest.replace("requireAdministrator", "asInvoker"),
            "1.5.0"
        )
        .is_err());
        assert!(render(rc, &manifest.replace("PerMonitorV2", "system"), "1.5.0").is_err());
        assert!(render(&rc.replace("@VERSION_TUPLE@", "1,2,3,4"), manifest, "1.5.0").is_err());
    }

    #[test]
    fn rc_must_attach_icon_manifest_and_version_exactly_once() {
        let original = include_str!("assets/app.rc");
        let manifest = include_str!("assets/app.manifest");
        for declaration in [
            "1 ICON \"app.ico\"",
            "1 24 \"app.manifest\"",
            "1 VERSIONINFO",
        ] {
            assert!(render(
                &original.replace(declaration, "// missing"),
                manifest,
                "1.5.0"
            )
            .is_err());
            assert!(render(&format!("{original}\n{declaration}\n"), manifest, "1.5.0").is_err());
        }
    }

    #[test]
    fn missing_kits_still_uses_path_and_versions_sort_numerically() {
        let root = std::env::temp_dir().join(format!(
            "nanostat-rc-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let executable = root.join("rc.exe");
        std::fs::write(&executable, b"fixture, never executed").unwrap();
        assert_eq!(
            find_rc(&root.join("missing"), Some(root.as_os_str())),
            Some(executable)
        );
        for version in ["10.0.9.0", "10.0.10.0"] {
            let directory = root.join("kits").join(version).join("x64");
            std::fs::create_dir_all(&directory).unwrap();
            std::fs::write(directory.join("rc.exe"), b"fixture").unwrap();
        }
        assert_eq!(
            find_rc(&root.join("kits"), Some(root.as_os_str())),
            Some(root.join("kits/10.0.10.0/x64/rc.exe"))
        );
    }
}
