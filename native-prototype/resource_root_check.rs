//! Check one explicit development resource root; never search ancestors or PATH.
//! This is a build-input check, not proof of executable provenance or successful capture.
use std::path::{Path, PathBuf};

pub const TOOL_NAME: &str = "PresentMon-2.6.0-x64.exe";

pub fn check(root: &Path) -> Result<PathBuf, String> {
    if !root.is_absolute() {
        return Err("resource root must be absolute".into());
    }
    let root = root
        .canonicalize()
        .map_err(|error| format!("resource root: {error}"))?;
    if !root.is_dir() {
        return Err("resource root is not a directory".into());
    }
    let tool = root.join("tools").join(TOOL_NAME);
    let resolved = tool
        .canonicalize()
        .map_err(|error| format!("{}: {error}", tool.display()))?;
    if !resolved.starts_with(&root) || !resolved.is_file() {
        return Err(
            "PresentMon must be a regular file contained in the explicit resource root".into(),
        );
    }
    Ok(resolved)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_exact_root_and_never_uses_an_ancestor() {
        let root = std::env::temp_dir().join(format!(
            "nanostat-resource-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        std::fs::create_dir(root.join("tools")).unwrap();
        std::fs::create_dir(root.join("child")).unwrap();
        let tool = root.join("tools").join(TOOL_NAME);
        std::fs::write(&tool, b"fixture, not an executable").unwrap();
        assert_eq!(check(&root).unwrap(), tool.canonicalize().unwrap());
        assert!(check(&root.join("child")).is_err());
        assert!(check(&tool).is_err());
        assert!(check(Path::new("relative-root")).is_err());
        // Unique test-only fixture retained for diagnosis. No shared paths are cleaned.
    }
}
