//! Worker-only fighter document transactions. Disk work never owns a callback lock.
use super::super::{SEQUENCES, STATE};
use super::{save, FighterProfiles, MenuSelection, SelectionCache, SettingsMenu, PROFILES};
use kirby_assist_core::fighters::fighter_profiles::profile_name;
use kirby_assist_core::sequence_config::{Catalog, SequenceLibrary};

pub(crate) fn live_load(kind: i32) -> Result<String, String> {
    let (path, temp, _) = save::fighter_paths(kind)?;
    let _access = save::LiveAccess::acquire()?;
    let source = save::live_source(&path, &temp)?.unwrap_or_default();
    validate(kind, &source, PROFILES.get().ok_or("Profiles unavailable")?)?;
    Ok(source)
}

fn validate(kind: i32, source: &str, profiles: &FighterProfiles) -> Result<Catalog, String> {
    let owner = profile_name(kind).ok_or("Unknown fighter profile")?;
    let catalog = Catalog::parse_fighter_toml(source, owner)?;
    catalog.validate(profiles)?;
    Ok(catalog)
}

fn check_clean(menu: Option<&SettingsMenu>, kind: i32) -> Result<(), String> {
    let Some(selection) = menu.and_then(|m| m.selections.get(&kind)) else { return Ok(()) };
    if selection.has_pending_rename() {
        return Err("Finish or cancel the in-game rename before live saving".into());
    }
    if selection.has_edits() {
        return Err(
            "Unsaved in-game fighter edits; save or discard them before live saving".into(),
        );
    }
    Ok(())
}

pub(crate) fn live_save(kind: i32, expected: &str, updated: &str) -> Result<(), String> {
    let paths = save::fighter_paths(kind)?;
    let profiles = PROFILES.get().ok_or("Profiles unavailable")?;
    let saved = SEQUENCES.get().ok_or("Fighter library unavailable")?;
    let profile = profiles.profile(kind).ok_or("Unknown fighter profile")?;
    let candidate = validate(kind, updated, profiles)?;
    let mut selection = super::selection_from_catalog(profile, kind, &candidate);
    let mut replacement = SequenceLibrary::from_catalog(candidate);

    // Claim before checking drafts. The mapper may still play, but visible editors
    // cannot introduce edits between this check and publication.
    let _access = save::LiveAccess::acquire()?;
    {
        let state = STATE.lock().map_err(|_| "Menu state unavailable")?;
        check_clean(state.presentation.settings_menu.as_ref(), kind)?;
    }
    {
        let library = saved.lock().map_err(|_| "Fighter library unavailable")?;
        save::check_entry_limit(
            library.len(),
            library.fighter_entries(kind),
            replacement.len(),
        )?;
    }
    // Check for conflicting disk edits even on a no-op, then leave playback alone.
    save::commit_live(&paths, expected, updated)?;
    if expected == updated { return Ok(()); }

    // Only the worker waits for an in-flight controller overlay to be restored.
    // Retire the old packed data and selection after releasing both guards.
    #[cfg(not(test))]
    let _mapping = loop {
        if let Some(guard) =
            super::super::controller::CallbackGuard::acquire(&super::super::MAPPING_CALLBACK)
        {
            break guard;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    };
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let mut library = saved.lock().unwrap_or_else(|e| e.into_inner());
    #[cfg(not(test))]
    if state.session_route.fighter_kind == Some(kind) { state.cancel(); }
    publish(
        &mut library,
        &mut replacement,
        state.presentation.settings_menu.as_mut(),
        kind,
        &mut selection,
    );
    Ok(())
}

fn publish(
    library: &mut SequenceLibrary,
    replacement: &mut SequenceLibrary,
    menu: Option<&mut SettingsMenu>,
    kind: i32,
    next: &mut MenuSelection,
) {
    library.swap_fighter(kind, replacement);
    let Some(menu) = menu else { return };
    let Some(old) = menu.selections.get_mut(&kind) else {
        return;
    };
    next.restore_after_reload(old);
    std::mem::swap(old, next);
    if menu.kind == Some(kind) {
        menu.invalidate();
        menu.resolved = SelectionCache::default();
        menu.view_revision = None;
        menu.passthrough_buttons = None;
        menu.resume_saved_state = false;
    }
}

#[cfg(test)]
owned_menu_tests! { reload;
    mod tests {
        use super::*;
        use kirby_assist_core::fighters::fighter_kinds::{KIRBY, MARIO};
        const SOURCE: &str = "[kirby.settings]\nshield_forecast=4\n[kirby.x.saved]\nstart_delay=0\nactions='wait:3'\n";

        #[test]
        fn validates_owner_limits_and_settings_before_publication() {
            let profiles = FighterProfiles::default();
            assert!(validate(MARIO, SOURCE, &profiles).is_err());
            assert!(validate(-1, "", &profiles).is_err());
            assert!(validate(KIRBY, &SOURCE.replace("forecast=4", "forecast=999999"), &profiles).is_err());
            assert!(validate(KIRBY, &SOURCE.replace("wait:3", "invalid"), &profiles).is_err());
            assert!(validate(KIRBY, &" ".repeat(524289), &profiles).is_err());
        }

        #[test]
        fn live_commit_rejects_stale_bytes_and_keeps_formatting_edits() {
            let _guard = save::WORKER_TEST.lock().unwrap();
            let _access = save::LiveAccess::acquire().unwrap();
            assert!(save::LiveAccess::acquire().is_err());
            assert!(save::try_ui_edit().is_none());
            let root = std::path::PathBuf::from(format!("live-editor-test-{}", std::process::id()));
            std::fs::create_dir(&root).unwrap();
            let paths = (root.join("kirby.toml"), root.join("draft"), root.join("backup"));
            save::commit_live(&paths, "", SOURCE).unwrap();
            let updated = format!("# edited\n{SOURCE}");
            save::commit_live(&paths, SOURCE, &updated).unwrap();
            assert!(save::commit_live(&paths, SOURCE, "").is_err());
            assert!(save::commit_live(&paths, SOURCE, SOURCE).is_err());
            save::commit_live(&paths, &updated, &updated).unwrap();
            assert_eq!(std::fs::read_to_string(&paths.0).unwrap(), updated);
            assert_eq!(std::fs::read_to_string(&paths.2).unwrap(), SOURCE);
            std::fs::remove_dir_all(root).unwrap();
        }

        #[test]
        fn live_reload_keeps_the_selected_l_mode_without_replaying_a_hold() {
            use kirby_assist_core::shared::native_input::{MAPPER_DPAD_UP, MAPPER_L};
            let profiles = FighterProfiles::default();
            let profile = profiles.profile(MARIO).unwrap();
            let presets = &profile.menu_options;
            let source = "[mario.dpad_up.swap]\nbuiltin='l_mode_swap'\ndefault=true\n";
            let catalog = validate(MARIO, source, &profiles).unwrap();
            let mut selection = super::super::selection_from_catalog(profile, MARIO, &catalog);
            selection.menu_hidden = true;
            for buttons in [0, MAPPER_DPAD_UP, 0, MAPPER_L] { selection.input(buttons, presets); }
            assert!(selection.auto_spacing_held());
            let mut menu = SettingsMenu { kind: Some(MARIO), ..Default::default() };
            menu.selections.insert(MARIO, selection);
            let mut library = SequenceLibrary::from_catalog(catalog);
            for extra in ["", "[mario.settings]\nshield_forecast=4\n"] {
                let catalog = validate(MARIO, &format!("{source}{extra}"), &profiles).unwrap();
                let mut next = super::super::selection_from_catalog(profile, MARIO, &catalog);
                let mut replacement = SequenceLibrary::from_catalog(catalog);
                publish(&mut library, &mut replacement, Some(&mut menu), MARIO, &mut next);
                let current = menu.current_mut().unwrap();
                assert!(current.l_spacing_selected());
                assert!(!current.auto_spacing_held());
                current.input(0, presets);
                current.input(MAPPER_L, presets);
                assert!(current.auto_spacing_held());
            }
            let current = menu.current_mut().unwrap();
            current.input(0, presets);
            current.input(MAPPER_DPAD_UP, presets);
            assert!(!current.l_spacing_selected());
        }

        #[test]
        fn protects_dirty_fighters_and_refreshes_active_settings() {
            let profiles = FighterProfiles::default();
            let profile = profiles.profile(KIRBY).unwrap();
            let catalog = validate(KIRBY, SOURCE, &profiles).unwrap();
            let mut next = super::super::selection_from_catalog(profile, KIRBY, &catalog);
            let mut menu = SettingsMenu {
                kind: Some(KIRBY), scope: true, view_revision: Some(0), ..Default::default()
            };
            menu.resolved.settings = Some(Default::default());
            let mut old = MenuSelection::new(&profile.menu_options);
            old.tuning = next.tuning;
            old.menu_hidden = false;
            old.set_training_category(MenuSelection::TELEMETRY_CATEGORY);
            menu.selections.insert(KIRBY, old);
            assert!(check_clean(Some(&menu), KIRBY).is_err());
            assert!(check_clean(Some(&menu), MARIO).is_ok());
            menu.selections.get_mut(&KIRBY).unwrap().tuning = Default::default();
            check_clean(Some(&menu), KIRBY).unwrap();
            let mut library = SequenceLibrary::default();
            let mut replacement = SequenceLibrary::from_catalog(catalog.clone());
            publish(&mut library, &mut replacement, Some(&mut menu), KIRBY, &mut next);
            assert_eq!(library.for_fighter(KIRBY), catalog);
            assert!(!menu.scope && menu.view_revision.is_none() && menu.resolved.settings.is_none());
            let current = menu.current().unwrap();
            assert_eq!(current.tuning, catalog.tuning[&KIRBY]);
            assert!(current.tcp_page() && !current.menu_hidden && !current.has_edits());
        }
    }
}
