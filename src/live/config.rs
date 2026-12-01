//! Startup-only SD configuration. sequences.txt is the sole ledge option catalog;
//! a missing file leaves empty menus with no compiled response fallback.
//! Technical: Loads and validates startup configuration and the SD-card sequence
//! catalog before the live hooks are installed.
//! Plain English: This module reads the user's settings and sequence choices at startup.
//!
//! Configuration precedence is whole-source selection: a catalog's
//! `[universal.settings]` replaces the legacy `config.txt` source, rather than
//! merging with it. Omitted keys then use `LiveConfig`'s Rust defaults. Missing
//! recipe files leave an empty catalog, not a compiled ledge-response fallback.
//! Fighter tuning and match-session controls are applied separately after load.
//! The worker joins before hooks are installed; text parsing and file recovery
//! do not belong in a per-frame callback.
use std::io::{self, Read};

use kirby_assist_core::{
    fighter_profiles::FighterProfiles,
    live_input::LiveConfig,
    sequence_config::{Catalog, SequenceLibrary, MAX_FILE_BYTES},
};

/// SD-card path for the legacy/shared live settings file.
const CONFIG_PATH: &str = "sd:/ultimate/kirby_assist/config.txt";
/// SD-card path for the optional sequence catalog.
const SEQUENCES_PATH: &str = "sd:/ultimate/kirby_assist/sequences.txt";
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
    super::settings_menu::recover_saved_file()?;
    let sequences = match read_optional_text(SEQUENCES_PATH)? {
        Some(source) => {
            Catalog::parse(&source).map_err(|error| format!("{SEQUENCES_PATH}: {error}"))?
        }
        None => Catalog::default(),
    };
    let config = if let Some(settings) = sequences.universal.as_deref() {
        LiveConfig::parse(settings).map_err(|error| format!("{SEQUENCES_PATH}: {error}"))?
    } else {
        match read_optional_text(CONFIG_PATH)? {
            Some(contents) => {
                LiveConfig::parse(&contents).map_err(|error| format!("{CONFIG_PATH}: {error}"))?
            }
            None => LiveConfig::default(),
        }
    };
    if let Ok(mut state) = super::STATE.lock() {
        state.settings_menu.get_or_insert_with(Default::default).load_appearance();
    }
    prepare_runtime(config, sequences)
}

fn read_optional_text(path: &str) -> Result<Option<String>, String> {
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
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
fn prepare_runtime(config: LiveConfig, mut sequences: Catalog) -> Result<LoadedConfig, String> {
    // Conflicts preserve the entire catalog; migration must not disable loading.
    // The reusable migration API reports the named choices for explicit resolution.
    if let Err(error) = sequences.migrate_mode_swap() {
        crate::logging::retain_startup(&format!(
            "configuration warning: legacy mode-swap migration skipped; original catalog preserved: {error}"
        ));
    }
    let mut profiles = FighterProfiles::default();
    profiles.validate()?;
    let sequences = sequences.for_build(true);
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
#[path = "../../tests/unit/live/config.rs"]
mod tests;
