//! Native hooks and telemetry. No menu, policy state, or controller overrides.
mod config;
pub mod game_reader;
mod live;
#[skyline::main(name = "game_reader")]
pub fn main() {
    live::install();
}
