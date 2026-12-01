use kirby_assist_core::settings_menu::Appearance;
use std::{
    io::{Read, Write},
    sync::Mutex,
    thread::JoinHandle,
};

const PATH: &str = "sd:/ultimate/kirby_assist/menu.json";
static WORKER: Mutex<Option<JoinHandle<Result<Appearance, String>>>> = Mutex::new(None);

pub(super) fn load() -> (Appearance, Option<String>) {
    let rollback = format!("{PATH}.menu.rollback");
    if !std::path::Path::new(PATH).exists() && std::path::Path::new(&rollback).exists() {
        let _ = std::fs::rename(&rollback, PATH);
    }
    let read = (|| {
        let file = std::fs::File::open(PATH)?;
        let mut bytes = Vec::new();
        file.take(4097).read_to_end(&mut bytes)?;
        Ok::<_, std::io::Error>(bytes)
    })();
    match read {
        Ok(bytes) if bytes.len() <= 4096 => match std::str::from_utf8(&bytes)
            .ok()
            .and_then(|s| Appearance::parse(s).ok())
        {
            Some(value) => (value, None),
            None => (
                Appearance::default(),
                Some("Invalid appearance file; using safe defaults".into()),
            ),
        },
        Ok(_) => (
            Appearance::default(),
            Some("Appearance file too large; using defaults".into()),
        ),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => (Appearance::default(), None),
        Err(error) => (
            Appearance::default(),
            Some(format!("Cannot load appearance: {error}")),
        ),
    }
}

pub(super) fn request(value: Appearance) -> String {
    let Ok(mut worker) = WORKER.try_lock() else {
        return "Appearance save busy; retry".into();
    };
    if worker.is_some() {
        return "Appearance save pending; retry after completion".into();
    }
    match std::thread::Builder::new()
        .name("menu-appearance-save".into())
        .spawn(move || {
            let text = value.to_json().map_err(|e| e.to_string())?;
            write_atomic(PATH, &text)?;
            Ok(value)
        }) {
        Ok(handle) => {
            *worker = Some(handle);
            "Saving appearance…".into()
        }
        Err(error) => format!("Cannot start appearance save: {error}"),
    }
}

pub(super) fn poll(current: Appearance) -> Option<String> {
    let mut worker = WORKER.try_lock().ok()?;
    if !worker.as_ref()?.is_finished() {
        return None;
    }
    Some(match worker.take()?.join() {
        Ok(Ok(saved)) if saved == current => "Appearance saved".into(),
        Ok(Ok(_)) => "Earlier appearance saved; newer changes unsaved — L + Y".into(),
        Ok(Err(error)) => format!("Appearance save failed: {error}"),
        Err(_) => "Appearance save worker failed; retry".into(),
    })
}

fn write_atomic(path: &str, text: &str) -> Result<(), String> {
    let temporary = format!("{path}.tmp");
    let result = (|| {
        let mut file = std::fs::File::create(&temporary).map_err(|e| e.to_string())?;
        file.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        drop(file);
        let saved = std::fs::read_to_string(&temporary).map_err(|e| e.to_string())?;
        if saved != text {
            return Err("Appearance verification failed".into());
        }
        let original = match std::fs::read_to_string(path) {
            Ok(source) => Some(source),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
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
mod tests {
    use super::*;
    #[test]
    fn completion_does_not_claim_newer_appearance_edits_were_saved() {
        let _guard = super::super::save_test_guard();
        let saved = Appearance::default();
        let mut current = saved;
        current.scale = 125;
        let handle = std::thread::spawn(move || Ok(saved));
        while !handle.is_finished() { std::thread::yield_now(); }
        *WORKER.lock().unwrap() = Some(handle);
        assert!(poll(current).unwrap().contains("newer changes unsaved"));
        assert!(poll(current).is_none());
    }

    #[test]
    fn atomic_preferences_replace_previous_settings_and_round_trip() {
        let directory = std::env::temp_dir().join(format!("kirby-menu-{}", std::process::id()));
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
