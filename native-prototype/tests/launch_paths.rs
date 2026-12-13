//! Path fixtures and serialization only: no product, bridge, collector, or window is launched.
//! The two capture checks only query existing/unknown paths and never create a directory or file.

#[path = "../src/launch_paths.rs"]
mod launch_paths;

use launch_paths::{capture, LaunchPathSet, LaunchPaths, PathObservation};
use serde_json::json;
use std::{
    io,
    path::{Path, PathBuf},
};

fn known(requested: &str, canonical: &str) -> PathObservation {
    PathObservation::resolve(Ok(PathBuf::from(requested)), |_| {
        Ok(PathBuf::from(canonical))
    })
}

#[test]
fn requested_and_canonical_fixture_preserve_distinct_spellings() {
    let requested = PathBuf::from(r"C:\portable\.\resources");
    let canonical = PathBuf::from(r"\\?\C:\portable\resources");
    let observed = PathObservation::resolve(Ok(requested.clone()), |path| {
        assert_eq!(path, requested.as_path());
        Ok(canonical.clone())
    });
    assert_eq!(observed.requested, Some(requested.display().to_string()));
    assert_eq!(observed.canonical, Some(canonical.display().to_string()));
    assert_eq!(observed.error, None);
    assert_ne!(observed.requested, observed.canonical);
}

#[test]
fn canonicalization_failure_preserves_request_and_real_resolver_error() {
    let requested = PathBuf::from(r"C:\missing\.\state");
    let error = io::Error::new(io::ErrorKind::NotFound, "fixture state directory missing");
    let expected_error = error.to_string();
    let observed = PathObservation::resolve(Ok(requested.clone()), |path| {
        assert_eq!(path, requested.as_path());
        Err(error)
    });
    assert_eq!(
        serde_json::to_value(observed).unwrap(),
        json!({
            "requested": requested.display().to_string(),
            "canonical": null,
            "error": expected_error,
        })
    );
}

#[test]
fn unavailable_image_or_cwd_request_is_null_and_never_canonicalized() {
    for message in ["current_exe fixture failure", "current_dir fixture failure"] {
        let error = io::Error::new(io::ErrorKind::PermissionDenied, message);
        let expected_error = error.to_string();
        let observed = PathObservation::resolve(Err(error), |_| {
            panic!("a failed request must not query or guess another path")
        });
        assert_eq!(
            serde_json::to_value(observed).unwrap(),
            json!({"requested": null, "canonical": null, "error": expected_error})
        );
    }
}

#[test]
fn fixed_schema_serializes_all_and_only_required_keys_including_nulls() {
    let record = LaunchPaths::new(
        42,
        1_735_689_600_123,
        LaunchPathSet {
            image: known(r"C:\payload\client.exe", r"\\?\C:\payload\client.exe"),
            resources: known(r"C:\payload\.", r"\\?\C:\payload"),
            state: PathObservation::resolve(Ok(PathBuf::from(r"C:\missing-state")), |_| {
                Err(io::Error::new(io::ErrorKind::NotFound, "missing state"))
            }),
            cwd: PathObservation::resolve(
                Err(io::Error::new(io::ErrorKind::PermissionDenied, "no cwd")),
                |_| panic!("failed cwd has no fallback"),
            ),
            trace: known(r"C:\records\launch.jsonl", r"\\?\C:\records\launch.jsonl"),
        },
    );
    let expected = json!({
        "event": "launch-paths",
        "schemaVersion": 1,
        "pid": 42,
        "recordedAtUnixMs": 1_735_689_600_123_i64,
        "paths": {
            "image": {
                "requested": r"C:\payload\client.exe",
                "canonical": r"\\?\C:\payload\client.exe",
                "error": null,
            },
            "resources": {
                "requested": r"C:\payload\.",
                "canonical": r"\\?\C:\payload",
                "error": null,
            },
            "state": {
                "requested": r"C:\missing-state",
                "canonical": null,
                "error": "missing state",
            },
            "cwd": {"requested": null, "canonical": null, "error": "no cwd"},
            "trace": {
                "requested": r"C:\records\launch.jsonl",
                "canonical": r"\\?\C:\records\launch.jsonl",
                "error": null,
            },
        },
    });
    assert_eq!(serde_json::to_value(&record).unwrap(), expected);
    let encoded = serde_json::to_string(&record).unwrap();
    assert!(!encoded.contains('\n'));
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&encoded).unwrap(),
        expected
    );
}

#[test]
fn missing_state_is_reported_without_creating_it_or_failing_capture() {
    let image = std::env::current_exe().unwrap();
    // An existing file cannot contain a state directory; no temporary fixture needs creating.
    let missing_state = image.join("state-that-cannot-exist");
    let resources = image.parent().unwrap();
    assert!(!missing_state.exists());
    let real_error = missing_state.canonicalize().unwrap_err().to_string();
    let record = capture(Some(&image), resources, &missing_state).unwrap();
    let value = serde_json::to_value(record).unwrap();
    assert_eq!(value["pid"], std::process::id());
    assert!(value["recordedAtUnixMs"].is_i64());
    assert_eq!(
        value["paths"]["image"]["requested"],
        image.display().to_string()
    );
    assert_eq!(
        value["paths"]["image"]["canonical"],
        image.canonicalize().unwrap().display().to_string()
    );
    assert_eq!(
        value["paths"]["resources"]["requested"],
        resources.display().to_string()
    );
    assert_eq!(
        value["paths"]["trace"]["requested"],
        image.display().to_string()
    );
    assert_eq!(
        value["paths"]["state"]["requested"],
        missing_state.display().to_string()
    );
    assert_eq!(value["paths"]["state"]["canonical"], serde_json::Value::Null);
    assert_eq!(value["paths"]["state"]["error"], real_error);
    assert!(!missing_state.exists());
}

#[test]
fn missing_state_does_not_affect_untraced_capture() {
    let image = std::env::current_exe().unwrap();
    let missing_state = image.join("untraced-state-that-cannot-exist");
    assert!(!missing_state.exists());
    assert_eq!(
        capture(None, Path::new("missing-resources"), &missing_state),
        None
    );
    assert!(!missing_state.exists());
}
