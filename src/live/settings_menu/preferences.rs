use super::{bump_content, MenuSelection};
use kirby_assist_core::settings_menu::Appearance;
use std::{
    io::{Read, Write},
    sync::Mutex,
};

const PATH: &str = kirby_assist_core::central_config::CONFIG_PATH;
const MAX_BYTES: usize = kirby_assist_core::sequence_config::MAX_FILE_BYTES as usize;
static WORKER_AVAILABLE: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(cfg!(test));

pub(super) fn worker_available() {
    WORKER_AVAILABLE.store(true, std::sync::atomic::Ordering::Release);
}

pub(super) fn update_appearance(
    selection: &mut MenuSelection,
    appearance: &mut kirby_assist_core::settings_menu::Appearance,
    status: &mut Option<String>,
) {
    *appearance = selection.appearance;
    if *status != selection.appearance_status {
        status.clone_from(&selection.appearance_status);
    }
    if let Some(message) = poll(*appearance) {
        *status = Some(message.clone());
        selection.appearance_status = Some(message);
        bump_content(selection);
    }
    if std::mem::take(&mut selection.appearance_save_requested) {
        let message = request(*appearance);
        *status = Some(message.clone());
        selection.appearance_status = Some(message);
        bump_content(selection);
    }
}

struct SaveRequest {
    value: Appearance,
    path: String,
}

#[derive(Default)]
struct SaveState {
    pending: Option<SaveRequest>,
    running: bool,
    result: Option<Result<Appearance, String>>,
}

static SAVE: Mutex<SaveState> = Mutex::new(SaveState {
    pending: None,
    running: false,
    result: None,
});

/// Restore the shared file before either gameplay or appearance is read.
pub(super) fn recover(path: &str) -> Result<(), String> {
    match std::fs::metadata(path) {
        Ok(_) => return Ok(()),
        Err(error) if super::save::is_not_found(&error) => {}
        Err(error) => return Err(error.to_string()),
    }
    let rollback = format!("{path}.menu.rollback");
    let source = match read_bounded(&rollback) {
        Ok(source) => source,
        Err(error) if super::save::is_not_found(&error) => return Ok(()),
        Err(error) => return Err(error.to_string()),
    };
    // Validate the same repairable source accepted by appearance saves, but
    // restore its original bytes rather than silently replacing preferences.
    kirby_assist_core::central_config::with_appearance(&source, Appearance::default())?;
    std::fs::rename(&rollback, path).map_err(|error| error.to_string())
}

pub(super) fn load() -> (Appearance, Option<String>) {
    match read_bounded(PATH) {
        Ok(source) => match kirby_assist_core::central_config::appearance(&source).ok() {
            Some(value) => (value, None),
            None => (
                Appearance::default(),
                Some("Invalid configuration menu section; using safe defaults".into()),
            ),
        },
        Err(error) if error.kind() == std::io::ErrorKind::InvalidData => (
            Appearance::default(),
            Some("Invalid or oversized configuration menu section; using safe defaults".into()),
        ),
        Err(error) if super::save::is_not_found(&error) => (Appearance::default(), None),
        Err(error) => (
            Appearance::default(),
            Some(format!("Cannot load appearance: {error}")),
        ),
    }
}

pub(super) fn request(value: Appearance) -> String {
    request_to(value, PATH.to_owned())
}

fn request_to(value: Appearance, path: String) -> String {
    if !WORKER_AVAILABLE.load(std::sync::atomic::Ordering::Acquire) {
        return "Appearance save unavailable: menu worker did not start".into();
    }
    let Ok(mut state) = SAVE.try_lock() else {
        return "Appearance save busy; retry".into();
    };
    if state.pending.is_some() || state.running || state.result.is_some() {
        return "Appearance save pending; retry after completion".into();
    }
    if let Err(message) = super::save::claim_appearance() {
        return message.into();
    }
    state.pending = Some(SaveRequest {
        value: value.validated(),
        path,
    });
    "Saving appearance…".into()
}

/// Runs only on the existing menu worker, outside game callbacks and STATE.
pub(super) fn process_pending() {
    let request = {
        let Ok(mut state) = SAVE.try_lock() else {
            return;
        };
        if state.running {
            return;
        }
        let Some(request) = state.pending.take() else {
            return;
        };
        state.running = true;
        request
    };
    let result = save_value(&request.path, request.value);
    let mut state = SAVE.lock().unwrap_or_else(|error| error.into_inner());
    state.result = Some(result);
    state.running = false;
}

pub(super) fn has_result() -> bool {
    SAVE.try_lock().is_ok_and(|state| state.result.is_some())
}

pub(super) fn poll(current: Appearance) -> Option<String> {
    let result = SAVE.try_lock().ok()?.result.take()?;
    super::save::finish_appearance();
    Some(match result {
        Ok(saved) if saved == current => "Appearance saved".into(),
        Ok(_) => "Earlier appearance saved; newer changes unsaved — select Save appearance".into(),
        Err(error) => format!("Appearance save failed: {error}"),
    })
}

fn save_value(path: &str, value: Appearance) -> Result<Appearance, String> {
    recover(path)?;
    let source = match read_bounded(path) {
        Ok(source) => Some(source),
        Err(error) if super::save::is_not_found(&error) => None,
        Err(error) => return Err(format!("Cannot read shared configuration: {error}")),
    };
    let text = kirby_assist_core::central_config::with_appearance(source.as_deref().unwrap_or_default(), value)?;
    write_atomic(path, &text, source.as_deref())?;
    Ok(value)
}

fn read_bounded(path: &str) -> Result<String, std::io::Error> {
    let file = std::fs::File::open(path)?;
    let mut bytes = Vec::new();
    file.take((MAX_BYTES + 1) as u64).read_to_end(&mut bytes)?;
    if bytes.len() > MAX_BYTES {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Configuration file too large",
        ));
    }
    String::from_utf8(bytes).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Configuration file is not UTF-8",
        )
    })
}

fn write_atomic(path: &str, text: &str, expected_source: Option<&str>) -> Result<(), String> {
    if text.len() > MAX_BYTES {
        return Err("Configuration file too large".into());
    }
    super::save::ensure_parent_directory(std::path::Path::new(path))?;
    let temporary = format!("{path}.tmp");
    let result = (|| {
        let mut file = std::fs::File::create(&temporary)
            .map_err(|e| format!("Cannot create {temporary}: {e}"))?;
        // Skyline does not grow ordinary writes beyond the allocated file size.
        file.set_len(text.len() as u64)
            .map_err(|e| format!("Cannot allocate {temporary}: {e}"))?;
        file.write_all(text.as_bytes())
            .map_err(|e| format!("Cannot write {temporary}: {e}"))?;
        file.sync_all()
            .map_err(|e| format!("Cannot flush {temporary}: {e}"))?;
        drop(file);
        let saved = read_bounded(&temporary).map_err(|e| e.to_string())?;
        if saved != text {
            return Err("Appearance verification failed".into());
        }
        let original = match read_bounded(path) {
            Ok(source) => Some(source),
            Err(error) if super::save::is_not_found(&error) => None,
            Err(error) => return Err(error.to_string()),
        };
        if original.as_deref() != expected_source {
            return Err("Shared configuration changed during save; retry".into());
        }
        let rollback = format!("{path}.menu.rollback");
        if original.is_some() && std::path::Path::new(&rollback).exists() {
            std::fs::remove_file(&rollback).map_err(|e| e.to_string())?;
        }
        if let Some(original) = original {
            super::save::replace_file(
                std::path::Path::new(path),
                std::path::Path::new(&temporary),
                &original,
                |from, to| std::fs::rename(from, to),
            )
        } else {
            std::fs::rename(&temporary, path).map_err(|e| e.to_string())
        }
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result
}

#[cfg(test)]
owned_menu_tests! { adapter;
    #[path = "../../../tests/unit/live/settings_menu/preferences.rs"]
    mod tests;
}
