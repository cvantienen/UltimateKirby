fn render_snapshot(
    published: &Mutex<Option<Arc<Snapshot>>>,
    retained: &mut Option<Arc<Snapshot>>,
) -> Option<Arc<Snapshot>> {
    if let Ok(current) = published.try_lock() {
        *retained = current.clone();
    }
    retained.clone()
}

// Included in the native menu and host tests so both compile this exact publication path.
// Technical: Publishes menu changes into the runtime settings and sequence state.
// Plain English: This included source applies what the player selected in the settings menu.
/// Publishes fixed battle text independently of menu visibility, revisions and save locks.
pub(super) fn publish_hud(selection: &MenuSelection, player_index: u32) {
    BATTLE_HUD.publish(selection, player_index);
}

/// Publishes a complete cached view or defers/retries when an edit/save lock is busy.
pub(super) fn publish(
    profile: &FighterProfile,
    selection: &MenuSelection,
    auto_mash: bool,
) -> bool {
    LIGHTWEIGHT_REQUESTED.store(selection.lightweight, Ordering::Release);
    REQUESTED_FIGHTER.store(profile.fighter_kind, Ordering::Release);
    let was_visible = MENU_VISIBLE.swap(!selection.menu_hidden, Ordering::AcqRel);
    #[cfg(not(test))]
    if was_visible != !selection.menu_hidden {
        crate::logging::runtime_event(if selection.menu_hidden { "Settings menu closed" } else { "Settings menu opened" });
    }
    if selection.menu_hidden {
        // Hidden binding/preview changes do not need snapshot/save locks once
        // the last visible view has been released. Keep deferred cleanup when
        // a save worker or renderer temporarily owns the relevant lock.
        if was_visible {
            DEFERRED_CLEAR.store(true, Ordering::Release);
        }
        finish_deferred_clear();
        return !DEFERRED_CLEAR.load(Ordering::Acquire);
    }
    let auto_mash = selection.effective_mode(
        kirby_assist_core::button_bindings::Mode::AutoMash,
        auto_mash,
    );
    let generation = VIEW_GENERATION.load(Ordering::Acquire);
    // Cursor refreshes do not allocate or retire text, so they remain safe
    // while a save worker blocks replacement of the cached strings.
    if selection.lightweight {
        if let Ok(mut cached) = VIEW.try_lock() {
            if cached.as_ref().is_some_and(|v| {
                v.revision == selection.revision && v.reusable(profile, selection, auto_mash, generation)
            }) {
                REQUESTED_REVISION.store(selection.revision, Ordering::Release);
                DEFERRED_CLEAR.store(false, Ordering::Release);
                return true;
            }
            if cached
                .as_mut()
                .and_then(Arc::get_mut)
                .is_some_and(|v| v.refresh_cursor(profile, selection, auto_mash, generation))
            {
                REQUESTED_REVISION.store(selection.revision, Ordering::Release);
                DEFERRED_CLEAR.store(false, Ordering::Release);
                return true;
            }
        }
    }
    let Some(_save_gate) = super::save::try_ui_edit() else {
        return false;
    };
    let Ok(next) = view::build(profile, selection, auto_mash, generation) else {
        return false;
    };
    let next = Arc::new(next);
    // Build outside the render lock; only swap complete owned snapshots under it.
    let Ok(mut view) = VIEW.try_lock() else {
        return false;
    };
    if VIEW_GENERATION.load(Ordering::Acquire) != generation {
        return false;
    }
    let retired = view.replace(next);
    REQUESTED_REVISION.store(selection.revision, Ordering::Release);
    DEFERRED_CLEAR.store(false, Ordering::Release);
    drop(view);
    drop(retired);
    true
}
