//! Explicit saves run off the drawing callback. Replacement never truncates the live config.
use crate::configuration::{TransportConfiguration, SWITCH_CONFIGURATION_FILE_PATH};
use std::{
    io::Write,
    sync::{
        mpsc::{sync_channel, SyncSender},
        Mutex,
    },
};

pub static SAVE_STATUS: Mutex<String> = Mutex::new(String::new());

/// Writes a same-directory temporary TOML, flushes it, then atomically renames over the destination.
/// A failure leaves the previous file intact; no legacy configuration is read or migrated.
pub fn save_configuration(
    path: &std::path::Path,
    configuration: TransportConfiguration,
) -> Result<(), String> {
    let text = configuration.to_toml()?;
    let temporary_path = path.with_extension("toml.pending");
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary_path)
        .map_err(|error| error.to_string())?;
    let result = (|| -> std::io::Result<()> {
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&temporary_path, path)
    })();
    // Only remove a temporary file created by this invocation; pre-existing files are not ours.
    match result {
        Ok(()) => Ok(()),
        Err(error) => {
            let _ = std::fs::remove_file(&temporary_path);
            Err(error.to_string())
        }
    }
}

/// Bounded queue keeps rendering responsive; failures are displayed rather than silently ignored.
pub fn start_save_worker() -> Result<SyncSender<TransportConfiguration>, String> {
    let (sender, receiver) = sync_channel::<TransportConfiguration>(1);
    std::thread::Builder::new()
        .name("autosmash-settings".into())
        .spawn(move || {
            for configuration in receiver {
                let message = match save_configuration(
                    std::path::Path::new(SWITCH_CONFIGURATION_FILE_PATH),
                    configuration,
                ) {
                    Ok(()) => "Saved to SD config.toml".into(),
                    Err(error) => format!("Save failed: {error}"),
                };
                if let Ok(mut status) = SAVE_STATUS.lock() {
                    *status = message;
                }
            }
        })
        .map_err(|error| error.to_string())?;
    Ok(sender)
}
