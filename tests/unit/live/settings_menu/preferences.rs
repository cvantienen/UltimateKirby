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
fn maintenance_consumes_appearance_completion_without_an_active_selection_or_owner() {
    let _guard = super::super::save_test_guard();
    for owner_present in [true, false] {
        super::super::save::claim_appearance().unwrap();
        SAVE.lock().unwrap().result = Some(Ok(Appearance::default()));
        super::super::super::STATE.lock().unwrap().presentation.settings_menu =
            owner_present.then(super::super::SettingsMenu::default);
        super::super::poll_maintenance();
        assert!(!super::super::save::busy());
        assert!(!has_result());
        let mut state = super::super::super::STATE.lock().unwrap();
        if let Some(menu) = state.presentation.settings_menu.as_ref() {
            assert_eq!(menu.appearance_status.as_deref(), Some("Appearance saved"));
        }
        state.presentation.settings_menu = None;
    }
}

#[test]
fn appearance_worker_serializes_saves_and_releases_gate_after_join() {
    let _guard = super::super::save_test_guard();
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("kirby-appearance-worker-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("menu.json");
    let value = Appearance::default();
    assert!(request_to(value, path.to_str().unwrap().to_owned()).starts_with("Saving appearance"));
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
    let path = blocker.join("menu.json").to_str().unwrap().to_owned();
    for _ in 0..2 {
        assert!(request_to(Appearance::default(), path.clone()).starts_with("Saving appearance"));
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
fn malformed_existing_preferences_can_be_replaced_by_valid_appearance() {
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("kirby-appearance-bounds-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("menu.json");
    let replacement = Appearance::default().to_json().unwrap();
    for original in [vec![b' '; MAX_BYTES + 1], vec![0xff, 0xfe]] {
        std::fs::write(&path, &original).unwrap();
        write_atomic(path.to_str().unwrap(), &replacement).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), replacement);
        assert!(!directory.join("menu.json.tmp").exists());
        assert!(!directory.join("menu.json.menu.rollback").exists());
    }
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn appearance_save_creates_missing_directory_and_replaces_shorter_file_exactly() {
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("kirby-appearance-first-{}", std::process::id()));
    let path = directory.join("ultimate/kirby_assist/menu.json");
    let name = path.to_str().unwrap();
    let first = Appearance {
        width: 1200,
        ..Appearance::default()
    };
    save_value(name, first).unwrap();
    assert_eq!(
        Appearance::parse(&read_bounded(name).unwrap()).unwrap(),
        first
    );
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
