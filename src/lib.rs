//! Start here: this is the Switch plugin's entry point, not a desktop program.
//! Skyline calls `main` when it loads this plugin inside Smash. `live::install`
//! loads shared settings and optional fighter sequence overrides, validates the
//! compiled fighter catalog, checks the executable signature, and registers callbacks.
//!
//! Reading order: `live.rs` for integration, core `live_input.rs` for
//! settings, `ledge_trap.rs` for response dispatch, and `native_input.rs` for
//! raw button conversion. docs/CODE_MAP.md connects those pieces step by step.
// Beginner map: this package connects to Smash; crates/kirby_assist_core holds
// ordinary Rust calculations. Start with that crate's examples/walkthrough.rs
// if pointers/hooks are new to you, then return here to follow the real path.
// `mod name;` includes name.rs in this crate; it does not start a thread or tool.
//! Technical: Declares the plugin modules and exposes Skyline's load entry point.
//! Plain English: This file wires the plugin together and starts it when Smash loads it.
/// Declares the narrow native ABI boundary used by the live integration.
mod game_ffi;
/// Declares the Switch runtime integration and hook orchestration.
mod live;
/// Training-only, memory-backed analysis and explicitly activated live tools.
mod diagnostics {
    /// Provides calibration capture and analysis routines.
    pub(crate) mod calibration;
    /// Provides grab-related diagnostic collection and reporting.
    pub(crate) mod grab_diagnostics;
    /// Provides the diagnostic logging backend.
    pub(crate) mod logging;
    pub(crate) mod lan;
    #[cfg(feature = "diagnostic-stream")]
    pub(crate) mod telemetry;
    #[cfg(not(feature = "diagnostic-stream"))]
    pub(crate) mod telemetry {
        pub(crate) fn ready() -> bool { false }
        pub(crate) fn enabled() -> bool { false }
        pub(crate) fn status() -> Option<String> { None }
        pub(crate) fn session() -> u64 { 0 }
        pub(crate) fn observe(_: bool) {}
        pub(crate) fn revoke() {}
        pub(crate) fn publish(_: kirby_assist_core::telemetry::Sample) {}
        pub(crate) fn toggle() -> Result<(), String> {
            Err("Telemetry is excluded from silent builds".into())
        }
    }
    #[cfg(feature = "diagnostic-stream")]
    pub(crate) mod continuous;
    /// Provides runtime performance measurements and reports.
    pub(crate) mod performance;
}
use diagnostics::{calibration, grab_diagnostics, logging, performance};

// This attribute generates the native entry point/module metadata Skyline needs.
// Adding a tool does not require another main function; extend the core policy
// and connect its observation/output in `live.rs` instead.
#[skyline::main(name = "kirby_assist")]
/// Initializes the live plugin integration when Skyline loads the module.
pub fn main() {
    live::install();
    #[cfg(feature = "diagnostic-stream")]
    diagnostics::continuous::start();
}
