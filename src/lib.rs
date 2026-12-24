//! Skyline plugin entry point. The live adapter validates startup configuration
//! and executable signatures before registering input-only assistance callbacks.
// Embedded menu suites belong to the host integration harnesses, not the plugin.
#[cfg(test)]
macro_rules! owned_menu_tests {
    ($suite:ident; $($items:item)*) => {};
}

#[cfg(test)]
macro_rules! owned_recorder_tests { () => {}; }

#[link(name = "imgui_smash", kind = "static")]
extern "C" {}

/// Declares the narrow native ABI boundary used by the live integration.
use kirby_assist_core::bridge::api;
#[path="reader_client.rs"] mod game_reader;
/// Declares the Switch runtime integration and hook orchestration.
mod live;

#[skyline::main(name = "kirby_assist")]
/// Initializes the live plugin integration when Skyline loads the module.
pub fn main() {
    live::install();
}
