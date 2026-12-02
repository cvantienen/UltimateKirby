//! A static saved-configuration selector. Its snapshot has only row labels and
//! saved names: no fighter status, motion or fighter data.
//! Strings are rebuilt only when a selection/row changes. ImGui still draws the
//! cached panel each render frame, as an immediate-mode GUI normally does.
//! Technical: Builds the static saved-configuration selector snapshot without
//! expanding the selected fighter's runtime menu.
//! Plain English: This module displays saved choices while keeping unused fighter
//! data compact.
use imgui_api::bindings::*;
use kirby_assist_core::{
    fighter_profiles::FighterProfile,
    session::MenuPresence,
    settings_menu::{MenuRow, MenuSelection},
};
use std::{
    ffi::{CStr, CString},
    sync::{
        atomic::{AtomicBool, AtomicI32, AtomicPtr, AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

#[path = "view.rs"]
/// Builds owned menu-text snapshots for the renderer.
mod view;
use view::SavedChoice;
use view::Snapshot;
#[path = "lightweight.rs"]
/// Publishes and draws the compact option-only selector.
mod lightweight;
use lightweight::palette;

/// Cached owned snapshot consumed by the immediate-mode renderer.
static VIEW: Mutex<Option<Arc<Snapshot>>> = Mutex::new(None);
thread_local! {
    static RENDER_VIEW: std::cell::RefCell<Option<Arc<Snapshot>>> = const { std::cell::RefCell::new(None) };
}
/// Signals that cached owned UI data must be released on a safe callback.
static DEFERRED_CLEAR: AtomicBool = AtomicBool::new(false);
/// Invalidates requests and snapshots across menu lifecycle transitions.
static VIEW_GENERATION: AtomicU64 = AtomicU64::new(0);

/// Identity of the row/action focus last sent to ImGui.
#[derive(Clone, Copy, Eq, PartialEq)]
struct FocusKey {
    fighter: i32,
    row: MenuRow,
    choice: usize,
    mode: u8,
    action: Option<usize>,
    revision: u64,
}

/// Last rendered focus identity and generation for avoiding redundant focus work.
static LAST_FOCUS: Mutex<Option<FocusKey>> = Mutex::new(None);
/// Tracks current menu presence using session-level lifecycle rules.
static PRESENCE: Mutex<MenuPresence> = Mutex::new(MenuPresence::new());
static MENU_CONTROLLER: Mutex<MenuPresence> = Mutex::new(MenuPresence::new());
static LAST_MAPPER_INPUT: Mutex<Option<Instant>> = Mutex::new(None);

pub(super) fn observe_menu_controller(now: Instant) {
    if let Ok(mut last) = LAST_MAPPER_INPUT.try_lock() {
        *last = Some(now);
    }
    if let Ok(mut presence) = MENU_CONTROLLER.try_lock() { presence.observe(now); }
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
    let Ok(last) = LAST_MAPPER_INPUT.try_lock() else { return; };
    if last.is_some_and(|seen| now.duration_since(seen) < Duration::from_millis(100)) {
        return;
    }
    let Some(config) = super::super::CONFIG.get() else { return; };
    if super::super::TRAINING_MODAL_HANDOFF.load(Ordering::Acquire)
        || super::super::TRAINING_PASSTHROUGH.load(Ordering::Acquire)
    {
        return;
    }
    let Some(hid) = selected_hid_buttons() else { return; };
    let physical = kirby_assist_core::native_input::menu_mapper_buttons(hid);
    let training = super::super::game::is_training_mode();
    let ready = if super::super::MASTER_IN_MATCH.load(Ordering::Acquire) {
        super::super::observations::battle_menu_ready_go()
    } else {
        None
    };
    super::poll_maintenance();
    let Ok(mut state) = super::super::STATE.try_lock() else { return; };
    if !super::super::RUNTIME_ENABLED.load(Ordering::Acquire) {
        return;
    }
    // A background presentation poll must never clear fighter routes or input owners.
    let battle = state.menu_battle_active && ready == Some(true);
    let menu = state.settings_menu.get_or_insert_with(super::SettingsMenu::default);
    let input = super::MenuInput {
        available: true,
        gameplay: false,
        bindings_blocked: true,
        safety_jump: false,
        fighter_kind: None,
        buttons: config.control_layout.policy_buttons(physical),
        physical,
        layout: config.control_layout,
        base: config.assist,
        mash_default: config.controls.auto_mash,
        grab_default: config.auto_spot_dodge,
        tech_default: config.controls.auto_tech,
        damage_defaults: [config.auto_di.enabled, config.auto_sdi],
        training: battle && training,
    };
    if battle {
        menu.input_retained_presentation(input);
    } else {
        menu.input(input);
    }
    if let Ok(mut presence) = MENU_CONTROLLER.try_lock() { presence.observe(now); }
}
/// Pending master-switch notification; its lifetime starts on first display.
static MASTER_TOAST: Mutex<kirby_assist_core::runtime_toggle::StatusNotice> =
    Mutex::new(kirby_assist_core::runtime_toggle::StatusNotice::new());
// A hidden/inactive toast needs no mutex on every shared-renderer callback.
/// Fast-path indicator that a master-switch toast may need rendering.
static MASTER_TOAST_PENDING: AtomicBool = AtomicBool::new(false);
/// Maximum display duration of the master-switch toast.
const MASTER_TOAST_LIFETIME: Duration = Duration::from_millis(1800);
/// Publishes confirmation from the input monitor without dropping a busy-frame update.
pub(super) fn show_master_status(enabled: bool) {
    crate::logging::runtime_event(if enabled { "Assistance enabled" } else { "Assistance disabled" });
    if let Ok(mut toast) = MASTER_TOAST.lock() {
        toast.publish(enabled);
        MASTER_TOAST_PENDING.store(true, Ordering::Release);
    }
}

use super::super::master_switch::selected_hid_buttons;

/// Updates session-presence state from the supplied local-fighter timestamp.
pub(super) fn observe_local_fighter(now: Instant) {
    if let Ok(mut presence) = PRESENCE.try_lock() {
        presence.observe(now);
    }
}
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
/// Requests the lightweight menu presentation for the next snapshot.
static LIGHTWEIGHT_REQUESTED: AtomicBool = AtomicBool::new(true);
/// Fighter kind requested for cached display publication.
static REQUESTED_FIGHTER: AtomicI32 = AtomicI32::new(-1);
/// Selection revision requested for cached display publication.
static REQUESTED_REVISION: AtomicU64 = AtomicU64::new(0);
// The installed host supplies its context through this setup callback. Older
// compatible hosts do not export imgui_get_context_export; importing that
// optional getter would stop Skyline from loading the entire plugin.
/// Host-owned ImGui context pointer initialized by the setup callback.
static CONTEXT: AtomicPtr<u64> = AtomicPtr::new(std::ptr::null_mut());
/// Publishes battle visibility and clears session diagnostics on exit.
pub(super) fn set_battle_active(active: bool) {
    let was_active = BATTLE_ACTIVE.swap(active, Ordering::AcqRel);
    if !active {
        clear_battle_hud();
    }
    if was_active && !active {
        crate::calibration::clear();
        crate::logging::clear_snapshot();
    }
    if !active {
        crate::logging::observe(false);
        crate::diagnostics::lan::revoke();
        crate::diagnostics::telemetry::revoke();
    }
}
/// Invalidates menu requests and defers owned snapshot destruction.
pub(super) fn clear() {
    VIEW_GENERATION.fetch_add(1, Ordering::AcqRel);
    MENU_VISIBLE.store(false, Ordering::Release);
    REQUESTED_FIGHTER.store(-1, Ordering::Release);
    set_battle_active(false);
    if let Ok(mut presence) = PRESENCE.try_lock() {
        presence.clear();
    }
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
    if let Ok(mut view) = VIEW.try_lock() {
        // Take first so the shared slot is empty before owned text is freed.
        let old = view.take();
        DEFERRED_CLEAR.store(false, Ordering::Release);
        drop(view);
        drop(old);
        crate::performance::health::view_bytes(0);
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
    CONTEXT.store(context, Ordering::Release);
    if !context.is_null() {
        igSetCurrentContext(context.cast());
    }
}
/// Latest master-switch confirmation. Expiry clears the pending flag under the
/// same lock as show_master_status, so it cannot discard a newly published toast.
fn current_master_status(now: Instant) -> Option<bool> {
    if !MASTER_TOAST_PENDING.load(Ordering::Acquire) {
        return None;
    }
    MASTER_TOAST.try_lock().ok().and_then(|mut toast| {
        let active = toast.visible(now, MASTER_TOAST_LIFETIME);
        if active.is_none() {
            MASTER_TOAST_PENDING.store(false, Ordering::Release);
        }
        active
    })
}
/// `None` while the presence lock is contended: callers keep their current state.
fn presence_fresh(now: Instant) -> Option<bool> {
    PRESENCE.try_lock().ok().map(|presence| presence.fresh(now))
}
/// Display size once the host context is usable; `None` skips this frame.
unsafe fn display_size() -> Option<ImVec2_c> {
    let context = CONTEXT.load(Ordering::Acquire);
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
    let now = Instant::now();
    // Fighter callbacks disappear during death/respawn. Battle presentation is
    // instead ended by the mapper's connected-controller + scene lifecycle;
    // local fighter presence remains a stricter gate for training-only UI work.
    let enabled = super::super::RUNTIME_ENABLED.load(Ordering::Acquire);
    let active = super::super::feature_activity_allowed();
    if !active {
        clear_battle_hud();
    }
    let local_fighter_present = presence_fresh(now) == Some(true);
    let training = enabled && BATTLE_ACTIVE.load(Ordering::Acquire)
        && local_fighter_present
        && super::super::game::is_training_mode();
    super::super::observe_training_tools(training);
    let _draw_time = training
        .then(|| crate::performance::health::Trace::new(crate::performance::health::Lane::Draw));
    if training {
        crate::performance::health::draw_tick(now);
    }
    // Profile/editor cleanup and save completion run on the existing mapper
    // callback. Rendering never applies edits or destroys the fighter roster.
    let Some(display) = display_size() else {
        return;
    };
    let toast = current_master_status(now);
    // There is no dependable character-select-only scene signal in this lightweight UI
    // callback. Show confirmation only after the chord instead of leaving a
    // label across unrelated menus and single-player screens.
    let status = toast;
    let menu_requested = enabled && MENU_VISIBLE.load(Ordering::Acquire)
        && MENU_CONTROLLER.try_lock().is_ok_and(|p| p.fresh(now))
        && !super::super::TRAINING_MODAL_HANDOFF.load(Ordering::Acquire);
    if !menu_requested {
        RENDER_VIEW.with(|retained| retained.borrow_mut().take());
        if status.is_none() {
            return;
        }
    }
    let scale = (display.y / 720.0).clamp(0.65, 3.0);
    if let Some(enabled) = status {
        draw_master_toast(scale, enabled, display);
    }
    if !menu_requested || !super::super::RUNTIME_ENABLED.load(Ordering::Acquire) {
        return;
    }
    let Some(view) = RENDER_VIEW.with(|retained| render_snapshot(&VIEW, &mut retained.borrow_mut())) else {
        return;
    };
    // A pending update may reuse the last complete card, but never another session.
    let lightweight = LIGHTWEIGHT_REQUESTED.load(Ordering::Acquire);
    if !view.matches_session(
        lightweight,
        REQUESTED_FIGHTER.load(Ordering::Acquire),
        VIEW_GENERATION.load(Ordering::Acquire),
    ) {
        return;
    }
    if lightweight {
        lightweight::draw(&view, display, scale);
        return;
    }
    draw_card(&view, display, scale * view.appearance.scale as f32 / 100.0);
}

include!("render_cache.rs");
include!("presentation.rs");

/// Registers the ImGui setup and draw callbacks when the feature is enabled.
pub(super) fn install() {
    imgui_api::imgui_setup_context(setup);
    imgui_api::imgui_smash_add_on_draw_frame(draw as *const std::ffi::c_void);
    let _ = std::thread::Builder::new()
        .name("kirby-menu-input".into())
        .stack_size(2 * 1024 * 1024)
        .spawn(|| loop {
            std::thread::sleep(Duration::from_millis(16));
            unsafe { poll_scene_menu(); }
        });
}
