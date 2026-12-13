//! Opt-in, read-only launch-path observations. These do not attest to loaded executable bytes.

use serde::Serialize;
use std::{
    io,
    path::{Path, PathBuf},
};

/// Keep the requested spelling separate from the OS canonicalization result.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct PathObservation {
    pub requested: Option<String>,
    pub canonical: Option<String>,
    pub error: Option<String>,
}

impl PathObservation {
    /// Resolve a supplied request without substituting a guessed path on either failure.
    /// Reject non-Unicode paths rather than recording a lossy display spelling.
    /// The resolver is injectable so fixtures need no filesystem changes.
    pub fn resolve(
        requested: io::Result<PathBuf>,
        canonicalize: impl FnOnce(&Path) -> io::Result<PathBuf>,
    ) -> Self {
        match requested {
            Ok(path) => {
                let requested = match path.to_str() {
                    Some(requested) => Some(requested.to_owned()),
                    None => {
                        return Self {
                            requested: None,
                            canonical: None,
                            error: Some("requested path is not valid Unicode".to_owned()),
                        };
                    }
                };
                match canonicalize(&path) {
                    Ok(canonical) => match canonical.to_str() {
                        Some(canonical) => Self {
                            requested,
                            canonical: Some(canonical.to_owned()),
                            error: None,
                        },
                        None => Self {
                            requested,
                            canonical: None,
                            error: Some("canonical path is not valid Unicode".to_owned()),
                        },
                    },
                    Err(error) => Self {
                        requested,
                        canonical: None,
                        error: Some(error.to_string()),
                    },
                }
            }
            Err(error) => Self {
                requested: None,
                canonical: None,
                error: Some(error.to_string()),
            },
        }
    }

    fn path(path: &Path) -> Self {
        Self::resolve(Ok(path.to_path_buf()), Path::canonicalize)
    }
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct LaunchPathSet {
    pub image: PathObservation,
    pub resources: PathObservation,
    pub state: PathObservation,
    pub cwd: PathObservation,
    pub trace: PathObservation,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchPaths {
    event: &'static str,
    schema_version: u32,
    pid: u32,
    recorded_at_unix_ms: i64,
    paths: LaunchPathSet,
}

impl LaunchPaths {
    /// Assemble a deterministic record; only capture samples the real clock and PID.
    pub fn new(pid: u32, recorded_at_unix_ms: i64, paths: LaunchPathSet) -> Self {
        Self {
            event: "launch-paths",
            schema_version: 1,
            pid,
            recorded_at_unix_ms,
            paths,
        }
    }
}

/// No trace request means no path queries, clock sampling, or directory creation.
/// Canonical paths retain the spelling returned by Path::canonicalize, including \\?\ on Windows.
pub fn capture(trace: Option<&Path>, resources: &Path, state: &Path) -> Option<LaunchPaths> {
    trace.map(|trace| {
        LaunchPaths::new(
            std::process::id(),
            chrono::Utc::now().timestamp_millis(),
            LaunchPathSet {
                image: PathObservation::resolve(std::env::current_exe(), Path::canonicalize),
                resources: PathObservation::path(resources),
                state: PathObservation::path(state),
                cwd: PathObservation::resolve(std::env::current_dir(), Path::canonicalize),
                trace: PathObservation::path(trace),
            },
        )
    })
}
