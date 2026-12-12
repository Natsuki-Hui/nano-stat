//! Read-only reuse of the production hardware contract and algorithms.
//! build-support.rs only adapts resource/lifecycle glue into our own OUT_DIR.

include!(concat!(env!("OUT_DIR"), "/hardware_mod.rs"));
