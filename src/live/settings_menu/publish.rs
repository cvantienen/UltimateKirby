// Every published snapshot stays in VIEW or RETIRED_VIEWS until the worker is
// its sole owner, including while draw holds a local Arc after clearing.
// A stalled/unavailable worker fills this bound and defers updates, never frees
// the renderer's last protected owner.
const RETIRED_VIEW_CAPACITY: usize = 16;
static RETIRED_VIEWS: Mutex<[Option<Arc<Snapshot>>; RETIRED_VIEW_CAPACITY]> =
    Mutex::new([const { None }; RETIRED_VIEW_CAPACITY]);

fn reclaim_retired_views() {
    let Ok(mut retired) = RETIRED_VIEWS.try_lock() else {
        return;
    };
    for slot in retired.iter_mut() {
        if slot.as_ref().is_some_and(|view| Arc::strong_count(view) == 1) {
            drop(slot.take());
        }
    }
}

/// Clears cached owners only when the published owner can be safely retired.
pub(super) fn finish_deferred_clear() {
    if !DEFERRED_CLEAR.load(Ordering::Acquire) {
        return;
    }
    let Some(_save_gate) = super::save::try_ui_edit() else {
        return;
    };
    let Ok(mut retained) = RENDER_VIEW.try_lock() else {
        return;
    };
    let Ok(mut published) = VIEW.try_lock() else {
        return;
    };
    if published.is_some() {
        let Ok(mut retired) = RETIRED_VIEWS.try_lock() else {
            return;
        };
        let Some(slot) = retired.iter_mut().find(|slot| slot.is_none()) else {
            return;
        };
        *slot = published.take();
    }
    // The retained owner is protected by either the newly retired publication
    // or an earlier retirement. A local draw owner may still outlive this call.
    retained.take();
    DEFERRED_CLEAR.store(false, Ordering::Release);
}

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
    REQUESTED_FIGHTER.store(profile.fighter_kind, Ordering::Release);
    let was_visible = MENU_VISIBLE.swap(!selection.menu_hidden, Ordering::AcqRel);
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
    let generation = VIEW_GENERATION.load(Ordering::Acquire);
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
    if view.is_some() {
        let Ok(mut retired) = RETIRED_VIEWS.try_lock() else {
            return false;
        };
        let Some(slot) = retired.iter_mut().find(|slot| slot.is_none()) else {
            return false;
        };
        *slot = view.replace(next);
    } else {
        *view = Some(next);
    }
    #[cfg(test)]
    REQUESTED_REVISION.store(selection.revision, Ordering::Release);
    DEFERRED_CLEAR.store(false, Ordering::Release);
    true
}
