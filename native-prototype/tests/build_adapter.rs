//! Run the build adapter's own transformation tests without exposing its private helpers.
//! These tests generate Rust text only; they do not run collectors or launch resource executables.
#![allow(dead_code)]

#[path = "../build-support.rs"]
mod build_support;
