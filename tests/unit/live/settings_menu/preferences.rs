use super::*;
#[test]
fn unchanged_appearance_status_retains_its_owned_text_during_polling() {
    let _guard = super::super::save_test_guard();
    let profiles = kirby_assist_core::fighters::fighter_profiles::FighterProfiles::default();
    let mut selection = MenuSelection::new(&profiles.profile(6).unwrap().menu_options);
    selection.appearance_status = Some("Appearance saved".into());
    let mut appearance = selection.appearance;
    let mut status = selection.appearance_status.clone();
    let pointer = status.as_ref().unwrap().as_ptr();
    for _ in 0..8 {
        update_appearance(&mut selection, &mut appearance, &mut status);
        assert_eq!(status.as_ref().unwrap().as_ptr(), pointer);
    }
    selection.appearance_status = Some("Changed appearance".into());
    update_appearance(&mut selection, &mut appearance, &mut status);
    assert_eq!(status, selection.appearance_status);
}

#[test]
fn completion_does_not_claim_newer_appearance_edits_were_saved() {
    let _guard = super::super::save_test_guard();
    let saved = Appearance::default();
    let mut current = saved;
    current.scale = 125;
    *SAVE.lock().unwrap() = SaveState::Complete(Ok(saved));
    assert!(poll(current).unwrap().contains("newer changes unsaved"));
    assert!(poll(current).is_none());
}

#[test]
fn maintenance_consumes_appearance_completion_without_an_active_selection_or_owner() {
    let _guard = super::super::save_test_guard();
    for owner_present in [true, false] {
        super::super::save::claim_appearance().unwrap();
        *SAVE.lock().unwrap() = SaveState::Complete(Ok(Appearance::default()));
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
    let path = directory.join("configs.toml");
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
    let path = blocker.join("configs.toml").to_str().unwrap().to_owned();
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
    assert!(matches!(*state, SaveState::Idle));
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
fn malformed_shared_configuration_is_never_replaced_by_appearance_save() {
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("kirby-appearance-bounds-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("configs.toml");
    for original in [vec![b' '; MAX_BYTES + 1], vec![0xff, 0xfe], b"[settings]\nenabled = invalid".to_vec(), b"[template.invalid]\nactions='invalid'".to_vec()] {
        std::fs::write(&path, &original).unwrap();
        assert!(save_value(path.to_str().unwrap(), Appearance::default()).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), original);
        assert!(!directory.join("configs.toml.tmp").exists());
    }
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn appearance_save_repairs_invalid_fields_and_preserves_extensions() {
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("kirby-appearance-repair-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("configs.toml");
    std::fs::write(&path, "[settings]\nauto_tech=true\n[menu]\nscale='large'\nobsolete=true\nshow_help=false\nfuture={value=7}\n").unwrap();
    save_value(path.to_str().unwrap(), Appearance::default()).unwrap();
    let saved = std::fs::read_to_string(&path).unwrap();
    assert_eq!(kirby_assist_core::config::document::appearance(&saved).unwrap(), Appearance::default());
    let value: toml::Value = saved.parse().unwrap();
    assert_eq!(value["settings"]["auto_tech"].as_bool(), Some(true));
    assert_eq!(value["menu"]["future"]["value"].as_integer(), Some(7));
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn appearance_save_creates_missing_directory_and_replaces_shorter_file_exactly() {
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("kirby-appearance-first-{}", std::process::id()));
    let path = directory.join("ultimate/kirby_assist/configs.toml");
    let name = path.to_str().unwrap();
    let first = Appearance {
        width: 1200,
        ..Appearance::default()
    };
    save_value(name, first).unwrap();
    assert_eq!(
        kirby_assist_core::config::document::appearance(&read_bounded(name).unwrap()).unwrap(),
        first
    );
    let next = Appearance::default();
    save_value(name, next).unwrap();
    assert_eq!(kirby_assist_core::config::document::appearance(&read_bounded(name).unwrap()).unwrap(), next);
    assert!(!path.with_file_name("configs.toml.tmp").exists());
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn atomic_preferences_replace_previous_settings_and_round_trip() {
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("kirby-menu-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("configs.toml");
    let name = path.to_str().unwrap();
    save_value(name, Appearance::default()).unwrap();
    let expected = Appearance {
        theme: 3,
        scale: 120,
        ..Appearance::default()
    };
    save_value(name, expected).unwrap();
    assert_eq!(
        kirby_assist_core::config::document::appearance(&std::fs::read_to_string(&path).unwrap()).unwrap(),
        expected
    );
    assert!(!directory.join("configs.toml.tmp").exists());
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn queued_appearance_save_merges_latest_external_settings_and_templates() {
    let _guard = super::super::save_test_guard();
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("kirby-appearance-external-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("configs.toml");
    std::fs::write(&path, "[settings]\nauto_tech=false\n").unwrap();
    let value = Appearance { theme: 3, ..Appearance::default() };
    assert!(request_to(value, path.to_str().unwrap().to_owned()).starts_with("Saving"));
    let latest = "[settings]\nauto_tech=true\n[menu]\nmetadata={values=[1,2]}\n[template.defend]\nstart_delay=0\nactions='shield:4'\n";
    std::fs::write(&path, latest).unwrap();
    process_pending();
    assert_eq!(poll(value).as_deref(), Some("Appearance saved"));
    let source = std::fs::read_to_string(&path).unwrap();
    let (config, catalog) = kirby_assist_core::config::document::parse(&source).unwrap();
    assert!(config.controls.auto_tech);
    assert_eq!(catalog.templates.len(), 1);
    assert!(source.contains("metadata"));
    assert_eq!(kirby_assist_core::config::document::appearance(&source).unwrap(), value);
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn atomic_save_refuses_external_edits_after_merge() {
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("kirby-appearance-conflict-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("configs.toml");
    let original = "[settings]\nauto_tech=false\n";
    let latest = "[settings]\nauto_tech=true\n";
    let text = kirby_assist_core::config::document::with_appearance(original, Appearance::default()).unwrap();
    std::fs::write(&path, latest).unwrap();
    assert!(write_atomic(path.to_str().unwrap(), &text, Some(original)).unwrap_err().contains("changed"));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), latest);
    assert!(!directory.join("configs.toml.tmp").exists());
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn appearance_recovery_accepts_only_repairable_menu_errors() {
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("kirby-appearance-repair-recovery-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("configs.toml");
    let rollback = directory.join("configs.toml.menu.rollback");
    let name = path.to_str().unwrap();
    let original = "[settings]\nauto_tech=true\n[menu]\nscale='large'\nobsolete=true\nshow_help=false\nfuture={value=7}\n[template.defend]\nstart_delay=0\nactions='shield:4'\n";
    std::fs::write(&rollback, original).unwrap();
    recover(name).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), original);
    assert!(!rollback.exists());
    save_value(name, Appearance::default()).unwrap();
    let saved: toml::Value = std::fs::read_to_string(&path).unwrap().parse().unwrap();
    assert_eq!(saved["settings"]["auto_tech"].as_bool(), Some(true));
    assert_eq!(saved["menu"]["future"]["value"].as_integer(), Some(7));
    assert_eq!(saved["template"]["defend"]["actions"].as_str(), Some("shield:4"));
    std::fs::remove_file(&path).unwrap();
    for invalid in ["[settings]\nauto_tech='invalid'\n[menu]\nscale='large'\n",
        "[template.bad]\nactions='invalid'\n[menu]\nscale='large'\n"] {
        std::fs::write(&rollback, invalid).unwrap();
        assert!(recover(name).is_err());
        assert!(!path.exists());
        assert_eq!(std::fs::read_to_string(&rollback).unwrap(), invalid);
    }
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn interrupted_appearance_write_preserves_gameplay_and_external_changes() {
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("kirby-appearance-recovery-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("configs.toml");
    let name = path.to_str().unwrap();
    let rollback = directory.join("configs.toml.menu.rollback");
    let original = "[settings]\nauto_tech=false\n";
    std::fs::write(&rollback, original).unwrap();
    recover(name).unwrap();
    assert_eq!(read_bounded(name).unwrap(), original);
    std::fs::write(&rollback, "invalid [").unwrap();
    recover(name).unwrap();
    assert_eq!(read_bounded(name).unwrap(), original);
    assert!(!rollback.exists());
    std::fs::write(&rollback, "invalid [").unwrap();
    std::fs::remove_file(&path).unwrap();
    assert!(save_value(name, Appearance::default()).is_err());
    assert_eq!(std::fs::read_to_string(&rollback).unwrap(), "invalid [");
    assert!(!path.exists());
    std::fs::write(&path, "").unwrap();
    assert!(write_atomic(name, original, None).is_err());
    assert_eq!(read_bounded(name).unwrap(), "");
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn appearance_first_save_recovers_verified_temporary_and_cleans_stale_rollback() {
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("kirby-appearance-interrupted-first-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("configs.toml");
    let temporary = directory.join("configs.toml.tmp");
    let rollback = directory.join("configs.toml.menu.rollback");
    let source = "[settings]\nauto_tech=true\n[menu]\ntheme=3\n";
    std::fs::write(&temporary, source).unwrap();
    assert!(recover(path.to_str().unwrap()).is_err());
    assert!(!path.exists());
    std::fs::rename(&temporary, temporary.with_added_extension("verified")).unwrap();
    recover(path.to_str().unwrap()).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), source);
    assert!(!temporary.exists());
    std::fs::write(&rollback, source).unwrap();
    recover(path.to_str().unwrap()).unwrap();
    assert!(!rollback.exists());
    save_value(path.to_str().unwrap(), Appearance::default()).unwrap();
    assert!(kirby_assist_core::config::document::parse(&std::fs::read_to_string(&path).unwrap()).unwrap().0.controls.auto_tech);
    std::fs::remove_dir_all(directory).unwrap();
}
