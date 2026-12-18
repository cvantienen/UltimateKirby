//! A static saved-configuration selector. Its snapshot has only row labels and
//! saved names: no fighter status, motion or fighter data.
//! Strings are rebuilt only when a selection/row changes. ImGui still draws the
//! cached panel each render frame, as an immediate-mode GUI normally does.
//! Technical: Builds the static saved-configuration selector snapshot without
//! expanding the selected fighter's runtime menu.
//! Plain English: This module displays saved choices while keeping unused fighter
//! data compact.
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
/// Builds owned menu-text snapshots for the renderer.
mod view;
use view::Snapshot;
#[path = "style.rs"]
/// Shared menu styling and independent battle HUD rendering.
mod style;
use style::palette;
#[path = "diagnostics.rs"]
mod diagnostics;
use diagnostics::{draw_log_report, recording_report, LogReport};

/// Cached owned snapshot consumed by the immediate-mode renderer.
static VIEW: Mutex<Option<Arc<Snapshot>>> = Mutex::new(None);
static RENDER_VIEW: Mutex<Option<Arc<Snapshot>>> = Mutex::new(None);
/// Signals that cached owned UI data must be released on a safe callback.
static DEFERRED_CLEAR: AtomicBool = AtomicBool::new(false);
/// Invalidates requests and snapshots across menu lifecycle transitions.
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
/// Pending master-switch notification; its lifetime starts on first display.
static MASTER_TOAST: Mutex<kirby_assist_core::runtime::runtime_toggle::StatusNotice> =
    Mutex::new(kirby_assist_core::runtime::runtime_toggle::StatusNotice::new());
// A hidden/inactive toast needs no mutex on every shared-renderer callback.
/// Fast-path indicator that a master-switch toast may need rendering.
static MASTER_TOAST_PENDING: AtomicBool = AtomicBool::new(false);
/// Maximum display duration of the master-switch toast.
const MASTER_TOAST_LIFETIME: Duration = Duration::from_millis(1800);
/// Publishes confirmation from the input monitor without dropping a busy-frame update.
static MASTER_TOAST_REQUEST: AtomicU8 = AtomicU8::new(0);

pub(super) fn show_master_status(enabled: bool) {
    MASTER_TOAST_REQUEST.store(if enabled { 2 } else { 1 }, Ordering::Release);
}

use super::super::master_switch::selected_hid_buttons;

/// Updates session-presence state from the supplied local-fighter timestamp.

// Display lifetime follows the battle, independently of expiring attack
// requests, hitstop, death and respawn. Master-switch probes above are separate
// read-only manager checks; menu rendering does not query fighter state.
/// Tracks whether the renderer should consider the battle menu active.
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
/// Atomic fast-path visibility state independent of cached view locking.
static MENU_VISIBLE: AtomicBool = AtomicBool::new(false);
/// Fighter kind requested for cached display publication.
static REQUESTED_FIGHTER: AtomicI32 = AtomicI32::new(-1);
/// Selection revision requested for cached display publication.
static REQUESTED_REVISION: AtomicU64 = AtomicU64::new(0);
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
/// Invalidates menu requests and defers owned snapshot destruction.
pub(super) fn clear() {
    VIEW_GENERATION.fetch_add(1, Ordering::AcqRel);
    MENU_VISIBLE.store(false, Ordering::Release);
    REQUESTED_FIGHTER.store(-1, Ordering::Release);
    set_battle_active(false);
    DEFERRED_CLEAR.store(true, Ordering::Release);
    finish_deferred_clear();
}
/// Acquires the UI/save gate and frees an invalidated snapshot without blocking.
pub(super) fn finish_deferred_clear() {
    if !DEFERRED_CLEAR.load(Ordering::Acquire) {
        return;
    }
    let Some(_save_gate) = super::save::try_ui_edit() else {
        return;
    };
    // Use the renderer's lock order and leave cleanup pending on contention.
    if let (Ok(mut retained), Ok(mut published)) = (RENDER_VIEW.try_lock(), VIEW.try_lock()) {
        let old = (retained.take(), published.take());
        DEFERRED_CLEAR.store(false, Ordering::Release);
        drop(published);
        drop(retained);
        drop(old);
    }
}

include!("publish.rs");


/// Constructs an ImGui color from normalized RGBA components.
fn color(r: f32, g: f32, b: f32, a: f32) -> ImVec4_c {
    ImVec4_c {
        x: r,
        y: g,
        z: b,
        w: a,
    }
}
/// Draws a cached NUL-terminated line with the native ImGui text API.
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
/// Latest master-switch confirmation. Expiry clears the pending flag under the
/// same lock as show_master_status, so it cannot discard a newly published toast.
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
/// `None` while the presence lock is contended: callers keep their current state.

/// Display size once the host context is usable; `None` skips this frame.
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
/// Draws the cached menu without querying fighter state or waiting on shared locks.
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

include!("presentation.rs");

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
