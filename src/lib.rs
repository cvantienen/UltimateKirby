//! Menu and input-only assistance. The reader invokes the registered mapper.
// Embedded menu suites belong to the host integration harnesses, not the plugin.
#[cfg(test)]
macro_rules! owned_menu_tests {
    ($suite:ident; $($items:item)*) => {};
}

#[link(name = "imgui_smash", kind = "static")]
extern "C" {}

use kirby_assist_core::bridge::api;
mod reader_client;
mod live;

#[skyline::main(name = "kirby_assist")]
/// Initializes the live plugin integration when Skyline loads the module.
pub fn main() {
    live::install();
}
