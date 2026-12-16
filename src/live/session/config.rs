//! Startup-only split TOML configuration. Missing fighter files leave empty menus;
//! there is no combined-file or compiled response fallback.
//! Technical: Loads and validates startup configuration and the SD-card sequence
//! catalog before the live hooks are installed.
//! Plain English: This module reads the user's settings and sequence choices at startup.
//!
//! Configuration comes only from `configs.toml`'s `[settings]` section.
//! An absent section and omitted keys use `LiveConfig`'s Rust defaults. Missing
//! recipe files leave an empty catalog, not a compiled ledge-response fallback.
//! Fighter tuning and match-session controls are applied separately after load.
//! The worker joins before hooks are installed; text parsing and file recovery
//! do not belong in a per-frame callback.
use std::io::{self, Read};

use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;

use kirby_assist_core::live_input::LiveConfig;

use kirby_assist_core::sequence_config::Catalog;

use kirby_assist_core::sequence_config::SequenceLibrary;

use kirby_assist_core::sequence_config::MAX_FILE_BYTES;

/// SD-card path for the optional sequence catalog.
const CONFIG_PATH: &str = kirby_assist_core::central_config::CONFIG_PATH;
const FIGHTERS_PATH: &str = "sd:/ultimate/kirby_assist/fighters";
const MAX_AGGREGATE_BYTES: u64 = 4 * 1024 * 1024;
/// Type alias for the loaded configuration, including the live config, fighter profiles, and sequence library.
/// Groups the validated settings, fighter profile catalog, and sequence library.
type LoadedConfig = (Box<LiveConfig>, FighterProfiles, SequenceLibrary);

// Full saved catalogs can exceed the native loader's 64 KiB stack when nested
// config/parser/allocator frames overlap. Join this startup-only worker before
// installing any hooks. Its stack and thread are released after loading.
/// Loads the configuration from the SD card, including the live config, fighter profiles, and sequence library.
/// Returns an error if the configuration cannot be loaded.
/// Runs the loader on a dedicated, enlarged stack and joins it before returning.
#[inline(never)]
pub(super) fn load_config() -> Result<LoadedConfig, String> {
    std::thread::Builder::new()
        .name("kirby-config-load".into())
        .stack_size(2 * 1024 * 1024)
        .spawn(load_on_worker)
        .map_err(|error| format!("Cannot start config loader: {error}"))?
        .join()
        .map_err(|_| "Config loader failed; no hooks installed".to_owned())?
}

/// Returning the large Copy config inline would retain config-sized slots on
/// the caller's small loader stack. This box is freed after publication.
/// Performs file recovery, catalog parsing, configuration parsing,
/// and runtime-profile preparation on the loader worker.
#[inline(never)]
fn load_on_worker() -> Result<LoadedConfig, String> {
    kirby_assist_core::fighters::fighter_data::initialize()
        .map_err(|error| format!("fighter catalog: {error}"))?;
    kirby_assist_core::fighters::fighter_data::prepare_grab_references()
        .map_err(|error| format!("grab references: {error}"))?;
    super::settings_menu::recover_saved_file();
    let (config, sequences) = load_catalog()?;
    if let Ok(mut state) = super::STATE.lock() {
        state.combat.reactions.prepare();
        state
            .presentation
            .settings_menu
            .get_or_insert_with(Default::default)
            .load_appearance();
    }
    prepare_runtime(config, sequences)
}

fn load_catalog() -> Result<(LiveConfig, Catalog), String> {
    let source = read_optional_text(CONFIG_PATH);
    let mut bytes = source.as_ref().ok().and_then(Option::as_ref).map_or(0, |s| s.len() as u64);
    let parsed = source.and_then(|source| {
        kirby_assist_core::central_config::parse_for_startup(source.as_deref().unwrap_or_default())
    });
    let (config, mut catalog) = match parsed {
        Ok((config, catalog, warnings)) => {
            log_config_warnings(CONFIG_PATH, warnings);
            (config, catalog)
        }
        Err(error) => {
            println!("[kirby_assist] startup: {CONFIG_PATH} unavailable ({error}); assistance and recording disabled");
            let mut config = LiveConfig::default();
            config.controls.enabled = false;
            config.battle_log_enabled = false;
            (config, Catalog::parse_toml("")?)
        }
    };
    let profiles = FighterProfiles::default();
    for profile in profiles.all_profiles() {
        let path = format!("{FIGHTERS_PATH}/{}.toml", profile.name);
        match read_optional_text(&path) {
            Ok(None) => {}
            Err(error) => println!("[kirby_assist] startup: fighter file skipped ({error})"),
            Ok(Some(source)) => {
                bytes += source.len() as u64;
                if bytes > MAX_AGGREGATE_BYTES {
                    println!("[kirby_assist] startup: aggregate config limit reached at {path}; remaining fighter files skipped");
                    break;
                }
                match merge_fighter_file(&mut catalog, &profiles, profile.name, &source) {
                    Ok(warnings) => log_config_warnings(&path, warnings),
                    Err(error) => println!("[kirby_assist] startup: fighter file {path} skipped ({error})"),
                }
            }
        }
    }
    Ok((config, catalog))
}

fn merge_fighter_file(
    catalog: &mut Catalog,
    profiles: &FighterProfiles,
    owner: &str,
    source: &str,
) -> Result<Vec<String>, String> {
    kirby_assist_core::sequence_config::toml_format::validate_owner(source, Some(owner))?;
    let (candidate, warnings) = Catalog::parse_toml_for_startup(source)?;
    candidate.validate(profiles)?;
    catalog.merge(candidate)?;
    Ok(warnings)
}

fn log_config_warnings(path: &str, warnings: Vec<String>) {
    for warning in warnings {
        println!("[kirby_assist] configuration warning: {path}: {warning}");
    }
}

fn read_optional_text(path: &str) -> Result<Option<String>, String> {
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(error) if super::settings_menu::missing_saved_file(&error) => return Ok(None),
        Err(error) => return Err(format!("{path}: {error}")),
    };
    read_bounded_text(file)
        .map(Some)
        .map_err(|error| format!("{path}: {error}"))
}

fn read_bounded_text(reader: impl Read) -> io::Result<String> {
    // Bound the read itself: metadata cannot prevent a file growing during load.
    let mut bytes = Vec::new();
    reader.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("file exceeds {MAX_FILE_BYTES} bytes"),
        ));
    }
    String::from_utf8(bytes).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

/// Prepares the runtime configuration, including fighter profiles and sequence library.
/// Returns the loaded configuration or an error if preparation fails.
/// Validates the profiles and build-filtered catalog, attaches shared
/// templates, and boxes the live configuration.
fn prepare_runtime(config: LiveConfig, sequences: Catalog) -> Result<LoadedConfig, String> {
    let mut profiles = FighterProfiles::default();
    profiles.validate()?;
    sequences.validate(&profiles)?;
    profiles.add_sequence_templates(&sequences.templates);
    // Keep dormant definitions compact. Only the selected fighter is expanded
    // by its session menu; no whole-roster static menu/timeline publication.
    Ok((
        Box::new(config),
        profiles,
        SequenceLibrary::from_catalog(sequences),
    ))
}

#[cfg(test)]
/// Host-side startup configuration regression tests.
#[path = "../../../tests/unit/live/config.rs"]
mod tests;
