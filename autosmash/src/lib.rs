//! Independent Smash Ultimate starter with diagnostics and read-only fighter observations.

// Reject ambiguous feature selection instead of quietly shipping a UI in a stream-only build.
#[cfg(all(feature = "stream-only", feature = "switch-overlay"))]
compile_error!("stream-only excludes the in-game UI; use --no-default-features --features stream-only");

mod configuration;
mod game_observation;
#[cfg(feature = "switch-overlay")]
mod menu;
mod observation;
#[cfg(feature = "switch-overlay")]
mod overlay;
mod protocol;
#[cfg(feature = "switch-overlay")]
mod settings_storage;
mod transport;

/// Skyline loads this entry point once when Smash starts.
/// Beginner explanation: start networking immediately; the optional card only displays its status.
#[skyline::main(name = "autosmash")]
pub fn main() {
    let configuration_result =
        std::fs::read_to_string(configuration::SWITCH_CONFIGURATION_FILE_PATH)
            .map_err(|file_error| file_error.to_string())
            .and_then(|configuration_text| {
                configuration::TransportConfiguration::parse(&configuration_text)
            });
    let (startup_configuration, startup_warning) = match configuration_result {
        Ok(configuration) => (configuration, None),
        Err(configuration_error) => (
            configuration::TransportConfiguration::default(),
            Some(configuration_error),
        ),
    };
    game_observation::install();
    transport::start(startup_configuration, startup_warning);
    #[cfg(feature = "switch-overlay")]
    overlay::install(startup_configuration);
}
