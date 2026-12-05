use kirby_assist_core::settings_menu::Appearance;
use std::{
    io::{Read, Write},
    sync::Mutex,
};

const PATH: &str = "sd:/ultimate/kirby_assist/menu.json";
const MAX_BYTES: usize = 4096;
static WORKER_AVAILABLE: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(cfg!(test));

pub(super) fn worker_available() {
    WORKER_AVAILABLE.store(true, std::sync::atomic::Ordering::Release);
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

pub(super) fn load() -> (Appearance, Option<String>) {
    let rollback = format!("{PATH}.menu.rollback");
    if !std::path::Path::new(PATH).exists() && std::path::Path::new(&rollback).exists() {
        let valid = read_bounded(&rollback)
            .ok()
            .and_then(|source| Appearance::parse(&source).ok())
            .is_some();
        if valid {
            let _ = std::fs::rename(&rollback, PATH);
        }
    }
    match read_bounded(PATH) {
        Ok(source) => match Appearance::parse(&source).ok() {
            Some(value) => (value, None),
            None => (
                Appearance::default(),
                Some("Invalid appearance file; using safe defaults".into()),
            ),
        },
        Err(error) if error.kind() == std::io::ErrorKind::InvalidData => (
            Appearance::default(),
            Some("Invalid or oversized appearance file; using safe defaults".into()),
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
    let text = value.to_json().map_err(|e| e.to_string())?;
    write_atomic(path, &text)?;
    Ok(value)
}

fn read_bounded(path: &str) -> Result<String, std::io::Error> {
    let file = std::fs::File::open(path)?;
    let mut bytes = Vec::new();
    file.take((MAX_BYTES + 1) as u64).read_to_end(&mut bytes)?;
    if bytes.len() > MAX_BYTES {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Appearance file too large",
        ));
    }
    String::from_utf8(bytes).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Appearance file is not UTF-8",
        )
    })
}

fn write_atomic(path: &str, text: &str) -> Result<(), String> {
    if text.len() > MAX_BYTES {
        return Err("Appearance file too large".into());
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
mod tests {
    use super::*;
    #[test]
    fn completion_does_not_claim_newer_appearance_edits_were_saved() {
        let _guard = super::super::save_test_guard();
        let saved = Appearance::default();
        let mut current = saved;
        current.scale = 125;
        SAVE.lock().unwrap().result = Some(Ok(saved));
        assert!(poll(current).unwrap().contains("newer changes unsaved"));
        assert!(poll(current).is_none());
    }

    #[test]
    fn appearance_worker_serializes_saves_and_releases_gate_after_join() {
        let _guard = super::super::save_test_guard();
        let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("kirby-appearance-worker-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("menu.json");
        let value = Appearance::default();
        assert!(
            request_to(value, path.to_str().unwrap().to_owned()).starts_with("Saving appearance")
        );
        assert!(super::super::save::busy());
        assert!(super::super::save::try_ui_edit().is_none());
        assert!(super::super::save::claim_appearance().is_err());
        assert!(request_to(value, path.to_str().unwrap().to_owned()).contains("pending"));
        assert!(
            !path.exists(),
            "Save input must not perform filesystem work"
        );
        assert!(
            poll(value).is_none(),
            "queued saves must not claim completion"
        );
        process_pending();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        loop {
            if let Some(message) = poll(value) {
                assert_eq!(message, "Appearance saved");
                break;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        }
        assert!(!super::super::save::busy());
        assert!(super::super::save::try_ui_edit().is_some());
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn failed_appearance_write_releases_gate_and_allows_retry() {
        let _guard = super::super::save_test_guard();
        let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("kirby-appearance-error-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let blocker = directory.join("not-a-directory");
        std::fs::write(&blocker, b"keep").unwrap();
        let path = blocker
            .join("menu.json")
            .to_str()
            .unwrap()
            .to_owned();
        for _ in 0..2 {
            assert!(
                request_to(Appearance::default(), path.clone()).starts_with("Saving appearance")
            );
            process_pending();
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
            loop {
                if let Some(message) = poll(Appearance::default()) {
                    assert!(message.starts_with("Appearance save failed:"));
                    break;
                }
                assert!(std::time::Instant::now() < deadline);
                std::thread::yield_now();
            }
            assert!(!super::super::save::busy());
        }
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn appearance_save_without_a_menu_worker_does_not_claim_the_save_gate() {
        let _guard = super::super::save_test_guard();
        WORKER_AVAILABLE.store(false, std::sync::atomic::Ordering::Release);
        let message = request(Appearance::default());
        worker_available();
        assert!(message.contains("unavailable"));
        assert!(!super::super::save::busy());
        let state = SAVE.lock().unwrap();
        assert!(state.pending.is_none() && !state.running && state.result.is_none());
    }

    #[test]
    fn appearance_save_defers_when_queue_is_locked_and_never_blocks_input() {
        let _guard = super::super::save_test_guard();
        let state = SAVE.lock().unwrap();
        assert!(request(Appearance::default()).contains("busy"));
        process_pending();
        drop(state);
        assert!(!super::super::save::busy());
    }

    #[test]
    fn oversized_existing_preferences_are_preserved_and_temporary_file_removed() {
        let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("kirby-appearance-bounds-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("menu.json");
        let original = vec![b' '; MAX_BYTES + 1];
        std::fs::write(&path, &original).unwrap();
        assert!(write_atomic(
            path.to_str().unwrap(),
            &Appearance::default().to_json().unwrap()
        )
        .is_err());
        assert_eq!(std::fs::read(&path).unwrap(), original);
        assert!(!directory.join("menu.json.tmp").exists());
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn appearance_save_creates_missing_directory_and_replaces_shorter_file_exactly() {
        let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("kirby-appearance-first-{}", std::process::id()));
        let path = directory.join("ultimate/kirby_assist/menu.json");
        let name = path.to_str().unwrap();
        let first = Appearance { width: 1200, ..Appearance::default() };
        save_value(name, first).unwrap();
        assert_eq!(Appearance::parse(&read_bounded(name).unwrap()).unwrap(), first);
        let next = Appearance::default();
        save_value(name, next).unwrap();
        assert_eq!(read_bounded(name).unwrap(), next.to_json().unwrap());
        assert!(!path.with_file_name("menu.json.tmp").exists());
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn atomic_preferences_replace_previous_settings_and_round_trip() {
        let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("kirby-menu-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("menu.json");
        let name = path.to_str().unwrap();
        write_atomic(name, &Appearance::default().to_json().unwrap()).unwrap();
        let expected = Appearance {
            theme: 3,
            scale: 120,
            ..Appearance::default()
        };
        write_atomic(name, &expected.to_json().unwrap()).unwrap();
        assert_eq!(
            Appearance::parse(&std::fs::read_to_string(&path).unwrap()).unwrap(),
            expected
        );
        assert!(!directory.join("menu.json.tmp").exists());
        std::fs::remove_dir_all(directory).unwrap();
    }
}
}
