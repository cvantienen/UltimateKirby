//! Start here: this is the Switch plugin's entry point, not a desktop program.
//! Skyline calls `main` when it loads this plugin inside Smash. `live::install`
//! loads shared settings and optional fighter sequence overrides, validates the
//! compiled fighter catalog, checks the executable signature, and registers callbacks.
//!
//! Reading order: `live.rs` for integration, core `live_input.rs` for
//! settings, `ledge_trap.rs` for response dispatch, and `native_input.rs` for
//! raw button conversion. docs/CODE_MAP.md connects those pieces step by step.
// Beginner map: this package connects to Smash; crates/kirby_assist_core holds
// ordinary Rust calculations. Follow live.rs for callbacks and the core policies
// for the controller decisions they consume.
// `mod name;` includes name.rs in this crate; it does not start a thread or tool.
//! Technical: Declares the plugin modules and exposes Skyline's load entry point.
//! Plain English: This file wires the plugin together and starts it when Smash loads it.
// Embedded menu suites belong to the host integration harnesses, not the plugin.
#[cfg(test)]
macro_rules! owned_menu_tests {
    ($suite:ident; $($items:item)*) => {};
}

#[link(name = "imgui_smash", kind = "static")]
extern "C" {}

/// Declares the narrow native ABI boundary used by the live integration.
pub mod game_reader;
/// Declares the Switch runtime integration and hook orchestration.
mod live;

// This attribute generates the native entry point/module metadata Skyline needs.
// Adding a tool does not require another main function; extend the core policy
// and connect its observation/output in `live.rs` instead.
#[skyline::main(name = "kirby_assist")]
/// Initializes the live plugin integration when Skyline loads the module.
pub fn main() {
    #[cfg(feature = "diagnostic")]
    {
        let _ = std::hint::black_box(live::install as fn());
        live::diagnose_passive_hook();
    }
    #[cfg(not(feature = "diagnostic"))]
    live::install();
}
