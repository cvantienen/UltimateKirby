#[cfg(not(test))]
macro_rules! native_menu {
    () => {
// A static saved-configuration selector. Its snapshot has only row labels and
// saved names: no fighter status, motion or fighter data.
// Strings are rebuilt only when a selection/row changes. ImGui still draws the
// cached panel each render frame, as an immediate-mode GUI normally does.
// Technical: Builds the static saved-configuration selector snapshot without
// expanding the selected fighter's runtime menu.
// Plain English: This module displays saved choices while keeping unused fighter
// data compact.
use super::save;
use imgui_api::bindings::*;
use kirby_assist_core::fighters::fighter_profiles::FighterProfile;
use kirby_assist_core::runtime::session::MenuPresence;
use kirby_assist_core::settings_menu::MenuSelection;
use std::{
    ffi::CStr,
    sync::{
        atomic::{AtomicBool, AtomicI32, AtomicPtr, AtomicU8, AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

#[path = "view.rs"]
mod view;
use view::Snapshot;
#[path = "style.rs"]
mod style;
use style::palette;
#[path = "diagnostics.rs"]
mod diagnostics;
use diagnostics::{draw_log_report, recording_report, LogReport};

static VIEW: Mutex<Option<Arc<Snapshot>>> = Mutex::new(None);
static RENDER_VIEW: Mutex<Option<Arc<Snapshot>>> = Mutex::new(None);
/// Signals that cached owned UI data must be released on a safe callback.
static DEFERRED_CLEAR: AtomicBool = AtomicBool::new(false);
static VIEW_GENERATION: AtomicU64 = AtomicU64::new(0);

/// Tracks current menu presence using session-level lifecycle rules.
static MENU_CONTROLLER: Mutex<MenuPresence> = Mutex::new(MenuPresence::new());
static LAST_MAPPER_INPUT: Mutex<Option<Instant>> = Mutex::new(None);

pub(super) fn observe_menu_controller(now: Instant) {
    if let Ok(mut last) = LAST_MAPPER_INPUT.try_lock() {
        *last = Some(now);
    }
    if let Ok(mut presence) = MENU_CONTROLLER.try_lock() {
        presence.observe(now);
    }
}

// Scene menus and pause screens need not call the battle mapper. Sample HID
// outside the renderer so publication and save maintenance never run on GPU submission.
unsafe fn poll_scene_menu() {
    if super::super::MAPPING_CALLBACK.load(Ordering::Acquire)
        || super::super::COMMAND_CALLBACK.load(Ordering::Acquire)
        || !super::super::RUNTIME_ENABLED.load(Ordering::Acquire)
    {
        return;
    }
    let now = Instant::now();
    let Ok(last) = LAST_MAPPER_INPUT.try_lock() else {
        return;
    };
    if last.is_some_and(|seen| now.saturating_duration_since(seen) < Duration::from_millis(100)) {
        return;
    }
    drop(last);
    let Some(config) = super::super::CONFIG.get() else {
        return;
    };
    if super::super::TRAINING_MODAL_HANDOFF.load(Ordering::Acquire)
        || super::super::TRAINING_PASSTHROUGH.load(Ordering::Acquire)
    {
        return;
    }
    static FIRST_POLL: AtomicBool = AtomicBool::new(false);
    let first = !FIRST_POLL.swap(true, Ordering::Relaxed);
    if first {
        println!("[kirby_assist] boot: scene-menu HID poll begin");
    }
    let Some(hid) = selected_hid_buttons() else {
        if first {
            println!("[kirby_assist] boot: scene-menu HID unavailable; poll skipped");
        }
        return;
    };
    if first {
        println!("[kirby_assist] boot: scene-menu HID returned; maintenance begin");
    }
    let physical = kirby_assist_core::shared::native_input::menu_mapper_buttons(hid);
    // Reserve both callback stages through maintenance and menu publication.
    // Checking their flags alone leaves a gap while the worker waits for STATE.
    let Some(_mapping) = super::super::controller::CallbackGuard::acquire(
        &super::super::MAPPING_CALLBACK,
    ) else {
        return;
    };
    let Some(_command) = super::super::controller::CallbackGuard::acquire(
        &super::super::COMMAND_CALLBACK,
    ) else {
        return;
    };
    let now = Instant::now();
    let Ok(last) = LAST_MAPPER_INPUT.try_lock() else {
        return;
    };
    if last.is_some_and(|seen| now.saturating_duration_since(seen) < Duration::from_millis(100))
        || !super::super::RUNTIME_ENABLED.load(Ordering::Acquire)
        || super::super::TRAINING_MODAL_HANDOFF.load(Ordering::Acquire)
        || super::super::TRAINING_PASSTHROUGH.load(Ordering::Acquire)
    {
        return;
    }
    drop(last);
    let scene = super::scene_sample(now);
    let training = scene.is_some_and(|sample| sample.training);
    let ready = scene.and_then(|sample| sample.ready);
    super::poll_maintenance();
    if first {
        println!("[kirby_assist] boot: scene-menu maintenance returned; input begin");
    }
    let Ok(mut state) = super::super::STATE.try_lock() else {
        return;
    };
    if !super::super::RUNTIME_ENABLED.load(Ordering::Acquire) {
        return;
    }
    // A background presentation poll must never clear fighter routes or input owners.
    let battle = state.presentation.menu_battle_active && ready != Some(false);
    let menu = state
        .presentation.settings_menu
        .get_or_insert_with(super::SettingsMenu::default);
    let input = super::MenuInput::from_controller(config, physical, battle && training);
    if battle {
        menu.input_retained_presentation(input);
    } else {
        menu.input(input);
    }
    if first {
        println!("[kirby_assist] boot: scene-menu input returned");
    }
    if let Ok(mut presence) = MENU_CONTROLLER.try_lock() {
        presence.observe(now);
    }
}
static MASTER_TOAST: Mutex<kirby_assist_core::runtime::runtime_toggle::StatusNotice> =
    Mutex::new(kirby_assist_core::runtime::runtime_toggle::StatusNotice::new());
// A hidden/inactive toast needs no mutex on every shared-renderer callback.
static MASTER_TOAST_PENDING: AtomicBool = AtomicBool::new(false);
const MASTER_TOAST_LIFETIME: Duration = Duration::from_millis(1800);
static MASTER_TOAST_REQUEST: AtomicU8 = AtomicU8::new(0);

pub(super) fn show_master_status(enabled: bool) {
    MASTER_TOAST_REQUEST.store(if enabled { 2 } else { 1 }, Ordering::Release);
}

use super::super::master_switch::selected_hid_buttons;

/// Updates session-presence state from the supplied local-fighter timestamp.

// Display lifetime follows the battle, independently of expiring attack
// requests, hitstop, death and respawn. Master-switch probes above are separate
// read-only manager checks; menu rendering does not query fighter state.
static BATTLE_ACTIVE: AtomicBool = AtomicBool::new(false);
static BATTLE_HUD: view::BattleHud = view::BattleHud::new();

pub(super) fn publish_battle_hud(selection: &MenuSelection) {
    if let Some(config) = super::super::CONFIG.get() {
        publish_hud(selection, config.player_index);
    } else {
        BATTLE_HUD.clear();
    }
}

pub(super) fn clear_battle_hud() {
    BATTLE_HUD.clear();
}
// Visibility must not depend on acquiring the cached-text mutex. A close
// request can arrive while ImGui is drawing the previous snapshot.
static MENU_VISIBLE: AtomicBool = AtomicBool::new(false);
static REQUESTED_FIGHTER: AtomicI32 = AtomicI32::new(-1);
// The installed host supplies its context through this setup callback. Older
// compatible hosts do not export imgui_get_context_export; importing that
// optional getter would stop Skyline from loading the entire plugin.
/// Host-owned ImGui context pointer initialized by the setup callback.
static CONTEXT: AtomicPtr<u64> = AtomicPtr::new(std::ptr::null_mut());
static CONTEXT_GETTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

unsafe fn resolve_context_getter() {
    let mut address = 0usize;
    let result = skyline::nn::ro::LookupSymbol(&mut address, c"imgui_get_context_export".as_ptr().cast());
    if result == 0 && address % 4 == 0 {
        CONTEXT_GETTER.store(address, Ordering::Release);
    }
}

unsafe fn refresh_context() -> *mut u64 {
    let context = CONTEXT.load(Ordering::Acquire);
    if !context.is_null() {
        return context;
    }
    let address = CONTEXT_GETTER.load(Ordering::Acquire);
    if address == 0 {
        return std::ptr::null_mut();
    }
    let getter: unsafe extern "C" fn() -> *mut u64 = std::mem::transmute(address);
    let context = getter();
    if context.is_null() || !context.is_aligned() {
        return std::ptr::null_mut();
    }
    // Prefer a context published by setup while the fallback lookup ran.
    CONTEXT.compare_exchange(
        std::ptr::null_mut(), context, Ordering::AcqRel, Ordering::Acquire,
    ).err().unwrap_or(context)
}
pub(super) fn set_battle_active(active: bool) {
    BATTLE_ACTIVE.store(active, Ordering::Release);
    if !active {
        clear_battle_hud();
    }
}
pub(super) fn clear() {
    VIEW_GENERATION.fetch_add(1, Ordering::AcqRel);
    MENU_VISIBLE.store(false, Ordering::Release);
    REQUESTED_FIGHTER.store(-1, Ordering::Release);
    set_battle_active(false);
    DEFERRED_CLEAR.store(true, Ordering::Release);
    finish_deferred_clear();
}

pub(super) use publication::{finish_deferred_clear, publish, publish_hud};
use publication::{reclaim_retired_views, render_snapshot};


fn color(r: f32, g: f32, b: f32, a: f32) -> ImVec4_c {
    ImVec4_c {
        x: r,
        y: g,
        z: b,
        w: a,
    }
}
unsafe fn card_text(value: &CStr) {
    // Native wrapping advances layout by the same height that gets drawn.
    igPushTextWrapPos(0.0);
    igTextUnformatted(value.as_ptr(), std::ptr::null());
    igPopTextWrapPos();
}
/// Stores the renderer-owned ImGui context supplied by the host setup callback.
unsafe extern "C" fn setup(context: *mut u64) {
    if context.is_aligned() {
        CONTEXT.store(context, Ordering::Release);
    }
}
fn current_master_status(now: Instant) -> Option<bool> {
    if !MASTER_TOAST_PENDING.load(Ordering::Acquire)
        && MASTER_TOAST_REQUEST.load(Ordering::Acquire) == 0
    {
        return None;
    }
    MASTER_TOAST.try_lock().ok().and_then(|mut toast| {
        match MASTER_TOAST_REQUEST.swap(0, Ordering::AcqRel) {
            1 => toast.publish(false),
            2 => toast.publish(true),
            _ => {}
        }
        let active = toast.visible(now, MASTER_TOAST_LIFETIME);
        if active.is_some() {
            MASTER_TOAST_PENDING.store(true, Ordering::Release);
        }
        if active.is_none() {
            MASTER_TOAST_PENDING.store(false, Ordering::Release);
        }
        active
    })
}

unsafe fn display_size() -> Option<ImVec2_c> {
    let context = refresh_context();
    if context.is_null() {
        return None;
    }
    igSetCurrentContext(context.cast());
    let io = igGetIO();
    if io.is_null() {
        return None;
    }
    let display = (*io).DisplaySize;
    (display.x.is_finite() && display.y.is_finite() && display.x > 0.0 && display.y > 0.0)
        .then_some(display)
}
unsafe extern "C" fn draw() {
    // The badge describes the last verified battle selection. Transient
    // route loss revokes gameplay independently during stock transitions.
    let hud_active = super::super::RUNTIME_ENABLED.load(Ordering::Acquire)
        && BATTLE_ACTIVE.load(Ordering::Acquire)
        && !super::super::TRAINING_PASSTHROUGH.load(Ordering::Acquire)
        && !super::super::TRAINING_MODAL_HANDOFF.load(Ordering::Acquire);
    let hud = BATTLE_HUD.current_when(hud_active);
    let toast_requested = MASTER_TOAST_PENDING.load(Ordering::Acquire)
        || MASTER_TOAST_REQUEST.load(Ordering::Acquire) != 0;
    let menu_visible = super::super::RUNTIME_ENABLED.load(Ordering::Acquire)
        && MENU_VISIBLE.load(Ordering::Acquire)
        && !super::super::TRAINING_MODAL_HANDOFF.load(Ordering::Acquire);
    if !menu_visible {
        diagnostics::deactivate_recording_report();
    }
    // The host can call this before the menu worker or battle callbacks run.
    if !toast_requested && hud.is_none() && !menu_visible {
        return;
    }
    let now = Instant::now();
    let menu_requested = menu_visible && MENU_CONTROLLER.try_lock().is_ok_and(|p| p.fresh(now));
    if !menu_requested {
        diagnostics::deactivate_recording_report();
    }
    let toast_display = if toast_requested { display_size() } else { None };
    let status = toast_display.and_then(|_| current_master_status(now));
    if !menu_requested && status.is_none() && hud.is_none() {
        return;
    }
    let Some(display) = toast_display.or_else(|| display_size()) else {
        return;
    };
    let scale = (display.y / 720.0).clamp(0.65, 3.0);
    if let Some(enabled) = status {
        draw_master_toast(scale, enabled, display);
    }
    if let Some((player, label, rgb)) = hud {
        style::draw_battle_hud(player, label, rgb, display, scale);
    }
    if !menu_requested || !super::super::RUNTIME_ENABLED.load(Ordering::Acquire) {
        return;
    }
    let Some(view) = RENDER_VIEW
        .try_lock()
        .ok()
        .and_then(|mut retained| render_snapshot(&VIEW, &mut retained))
    else {
        return;
    };
    // A pending update may reuse the last complete card, but never another session.
    if !MENU_VISIBLE.load(Ordering::Acquire) || !view.matches_session(
        REQUESTED_FIGHTER.load(Ordering::Acquire),
        VIEW_GENERATION.load(Ordering::Acquire),
    ) {
        return;
    }
    let menu_scale = view.appearance.ui_scale(display.y);
    draw_card(&view, display, menu_scale);
}

#[path = "presentation.rs"]
mod presentation;
use presentation::{draw_card, draw_master_toast, icon_label, section, MenuIcon};

/// Registers the ImGui setup and draw callbacks when the feature is enabled.
pub(super) fn install() {
    imgui_api::imgui_setup_context(setup);
    unsafe { resolve_context_getter(); }
    println!("[kirby_assist] menu: registered setup/draw; late-context fallback={}", CONTEXT_GETTER.load(Ordering::Acquire) != 0);
    imgui_api::imgui_smash_add_on_draw_frame(draw as *const std::ffi::c_void);
    let worker = std::thread::Builder::new()
        .name("kirby-menu-input".into())
        .stack_size(2 * 1024 * 1024)
        .spawn(|| {
            super::preferences::worker_available();
            loop {
                std::thread::sleep(Duration::from_millis(16));
                reclaim_retired_views();
                finish_deferred_clear();
                super::preferences::process_pending();
                diagnostics::refresh_recording_report();
                unsafe {
                    poll_scene_menu();
                }
            }
        });
    if let Err(error) = worker {
        println!("[kirby_assist] menu: input worker failed: {error}");
    }
}

    };
}
#[cfg(not(test))]
native_menu!();

/// Shared production publication logic, also compiled by the host harness.
pub(super) mod publication {
    use super::*;

    // Every published snapshot stays in VIEW or RETIRED_VIEWS until the worker is
    // its sole owner, including while draw holds a local Arc after clearing.
    // A stalled/unavailable worker fills this bound and defers updates, never frees
    // the renderer's last protected owner.
    pub(super) const RETIRED_VIEW_CAPACITY: usize = 16;
    pub(super) static RETIRED_VIEWS: Mutex<[Option<Arc<Snapshot>>; RETIRED_VIEW_CAPACITY]> =
        Mutex::new([const { None }; RETIRED_VIEW_CAPACITY]);

    pub(super) fn reclaim_retired_views() {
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
    pub(crate) fn finish_deferred_clear() {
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

    pub(super) fn render_snapshot(
        published: &Mutex<Option<Arc<Snapshot>>>,
        retained: &mut Option<Arc<Snapshot>>,
    ) -> Option<Arc<Snapshot>> {
        if let Ok(current) = published.try_lock() {
            *retained = current.clone();
        }
        retained.clone()
    }

    // Native rendering and host tests compile the same publication module.
    pub(crate) fn publish_hud(selection: &MenuSelection, player_index: u32) {
        BATTLE_HUD.publish(selection, player_index);
    }

    pub(crate) fn publish(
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
        // Do not rebuild owned text when no publication slot can accept it.
        let Ok(current) = VIEW.try_lock() else {
            return false;
        };
        if current.is_some() {
            let Ok(retired) = RETIRED_VIEWS.try_lock() else {
                return false;
            };
            if retired.iter().all(Option::is_some) {
                return false;
            }
        }
        drop(current);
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
}
