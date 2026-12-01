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
    native_input::HANDHELD_NPAD_ID,
    session::MenuPresence,
    settings_menu::{MenuRow, MenuSelection},
};
use std::{
    ffi::{CStr, CString},
    sync::{
        atomic::{AtomicBool, AtomicI32, AtomicPtr, AtomicU64, Ordering},
        Mutex,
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
static VIEW: Mutex<Option<Snapshot>> = Mutex::new(None);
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
    let ready = super::super::observations::battle_menu_ready_go();
    super::poll_maintenance();
    let Ok(mut state) = super::super::STATE.try_lock() else { return; };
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
/// Pending master-switch notification and its creation time.
static MASTER_TOAST: Mutex<Option<(bool, Instant)>> = Mutex::new(None);
// A hidden/inactive toast needs no mutex on every shared-renderer callback.
/// Fast-path indicator that a master-switch toast may need rendering.
static MASTER_TOAST_PENDING: AtomicBool = AtomicBool::new(false);
/// Maximum display duration of the master-switch toast.
const MASTER_TOAST_LIFETIME: Duration = Duration::from_millis(1800);
/// Publishes a switch status if the toast slot can be acquired immediately.
pub(super) fn show_master_status(enabled: bool) {
    crate::logging::runtime_event(if enabled { "Assistance enabled" } else { "Assistance disabled" });
    if let Ok(mut toast) = MASTER_TOAST.try_lock() {
        *toast = Some((enabled, Instant::now()));
        MASTER_TOAST_PENDING.store(true, Ordering::Release);
    }
}

/// Serializes and debounces the physical master-switch gesture.
static MASTER_GESTURE: Mutex<kirby_assist_core::runtime_toggle::RuntimeToggle> =
    Mutex::new(kirby_assist_core::runtime_toggle::RuntimeToggle::new());
/// Monotonic origin used for switch sampling cadence.
static MASTER_CLOCK: Mutex<Option<Instant>> = Mutex::new(None);
/// Most recent quarter-second match-lock probe tick.
static MASTER_PROBE_TICK: AtomicU64 = AtomicU64::new(u64::MAX);

/// Native HID style mask for a full-key controller.
const NPAD_STYLE_FULL_KEY: u32 = 0x1;
/// Native HID style mask for handheld controls.
const NPAD_STYLE_HANDHELD: u32 = 0x2;
/// Native HID style mask for paired Joy-Cons.
const NPAD_STYLE_JOY_DUAL: u32 = 0x4;
/// Native HID style mask for a left Joy-Con.
const NPAD_STYLE_JOY_LEFT: u32 = 0x8;
/// Native HID style mask for a right Joy-Con.
const NPAD_STYLE_JOY_RIGHT: u32 = 0x10;
/// Native HID style mask for a GameCube controller.
const NPAD_STYLE_GAMECUBE: u32 = 0x20;

/// Reads the selected player's current native HID button bitfield.
unsafe fn selected_hid_buttons() -> Option<u64> {
    let player = super::super::CONFIG.get()?.player_index;
    let ids = [
        player,
        if player == 0 {
            HANDHELD_NPAD_ID
        } else {
            u32::MAX
        },
    ];
    for id in ids {
        if id == u32::MAX {
            continue;
        }
        let style = nnsdk::nn::hid::GetNpadStyleSet(&id).flags;
        if style == 0 {
            continue;
        }
        if style & NPAD_STYLE_GAMECUBE != 0 {
            let mut state = nnsdk::nn::hid::NpadGcState::default();
            nnsdk::nn::hid::GetNpadGcState(&mut state, &id);
            return Some(state.Buttons);
        }
        let mut state = nnsdk::nn::hid::NpadHandheldState::default();
        if style & NPAD_STYLE_FULL_KEY != 0 {
            nnsdk::nn::hid::GetNpadFullKeyState(&mut state, &id);
        } else if style & NPAD_STYLE_HANDHELD != 0 {
            nnsdk::nn::hid::GetNpadHandheldState(&mut state, &id);
        } else if style & NPAD_STYLE_JOY_DUAL != 0 {
            nnsdk::nn::hid::GetNpadJoyDualState(&mut state, &id);
        } else if style & NPAD_STYLE_JOY_LEFT != 0 {
            nnsdk::nn::hid::GetNpadJoyLeftState(&mut state, &id);
        } else if style & NPAD_STYLE_JOY_RIGHT != 0 {
            nnsdk::nn::hid::GetNpadJoyRightState(&mut state, &id);
        } else {
            continue;
        }
        return Some(state.Buttons);
    }
    None
}

/// Disarms the switch recognizer when the gesture cannot be sampled.
fn disarm_master_gesture() {
    if let Ok(mut gesture) = MASTER_GESTURE.try_lock() {
        gesture.disarm();
    }
}
/// Refreshes the master lock from an existing read-only battle observation.
unsafe fn refresh_match_lock() {
    super::super::refresh_master_match_lock(super::super::observations::battle_menu_ready_go());
}

/// Samples master-toggle input, rate-limits locked-match probes, and applies a completed gesture.
unsafe fn poll_master_switch() {
    if !super::super::CONFIG
        .get()
        .is_some_and(|config| config.controls.enabled)
    {
        return;
    }
    super::super::MASTER_PULSE_REQUESTED.store(true, Ordering::Relaxed);
    let elapsed = {
        let Ok(mut clock) = MASTER_CLOCK.try_lock() else {
            return;
        };
        clock.get_or_insert_with(Instant::now).elapsed()
    };
    let probe_tick = (elapsed.as_millis() / 250) as u64;
    let periodic_probe = MASTER_PROBE_TICK.swap(probe_tick, Ordering::Relaxed) != probe_tick;
    // During a locked match the master gesture cannot activate. Avoid native
    // HID reads on repeated render callbacks; retain the existing 4Hz unlock
    // probe so leaving battle remains observable without mapper callbacks.
    if super::super::MASTER_IN_MATCH.load(Ordering::Acquire) {
        if periodic_probe {
            refresh_match_lock();
        }
        if super::super::MASTER_IN_MATCH.load(Ordering::Acquire) {
            disarm_master_gesture();
            return;
        }
    }
    let Some(buttons) = selected_hid_buttons() else {
        disarm_master_gesture();
        return;
    };
    if buttons & kirby_assist_core::runtime_toggle::CHORD
        == kirby_assist_core::runtime_toggle::CHORD
    {
        refresh_match_lock();
    }
    let blocked = super::super::MASTER_IN_MATCH.load(Ordering::Acquire);
    let toggled = MASTER_GESTURE
        .try_lock()
        .is_ok_and(|mut gesture| gesture.sample(buttons, blocked, elapsed));
    if toggled {
        super::super::set_runtime_enabled(!super::super::RUNTIME_ENABLED.load(Ordering::Acquire));
    }
}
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
        let active = toast
            .as_ref()
            .copied()
            .filter(|(_, shown)| now.duration_since(*shown) < MASTER_TOAST_LIFETIME);
        if active.is_none() {
            *toast = None;
            MASTER_TOAST_PENDING.store(false, Ordering::Release);
        }
        active.map(|(enabled, _)| enabled)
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
    poll_master_switch();
    let active = super::super::feature_activity_allowed();
    if !active {
        clear_battle_hud();
    }
    let local_fighter_present = presence_fresh(now) == Some(true);
    let training = BATTLE_ACTIVE.load(Ordering::Acquire)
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
    let toast = current_master_status(now);
    // There is no dependable character-select-only scene signal in this lightweight UI
    // callback. Show confirmation only after the chord instead of leaving a
    // label across unrelated menus and single-player screens.
    let status = toast.filter(|_| !super::super::MASTER_IN_MATCH.load(Ordering::Acquire) || active);
    let menu_requested = MENU_VISIBLE.load(Ordering::Acquire)
        && MENU_CONTROLLER.try_lock().is_ok_and(|p| p.fresh(now))
        && !super::super::TRAINING_MODAL_HANDOFF.load(Ordering::Acquire);
    if status.is_none() && !menu_requested {
        return;
    }
    let Some(display) = display_size() else {
        return;
    };
    let scale = (display.y / 720.0).clamp(0.65, 3.0);
    if let Some(enabled) = status {
        draw_master_toast(scale, enabled, display);
    }
    if !menu_requested {
        return;
    }
    let Ok(view_guard) = VIEW.try_lock() else {
        return;
    };
    let Some(view) = view_guard.as_ref() else {
        return;
    };
    // A busy save may postpone replacement; reject mismatched fighter, layout,
    // revision or lifecycle generation before reading cached content.
    let lightweight = LIGHTWEIGHT_REQUESTED.load(Ordering::Acquire);
    if !view.matches_request(
        lightweight,
        REQUESTED_FIGHTER.load(Ordering::Acquire),
        REQUESTED_REVISION.load(Ordering::Acquire),
        VIEW_GENERATION.load(Ordering::Acquire),
    ) {
        return;
    }
    if lightweight {
        lightweight::draw(view, display, scale);
        return;
    }
    draw_card(view, display, scale * view.appearance.scale as f32 / 100.0);
}

/// Window flags shared by every overlay: never focused, clickable or persisted.
const OVERLAY_FLAGS: i32 = (ImGuiWindowFlags_NoDecoration
    | ImGuiWindowFlags_NoScrollbar
    | ImGuiWindowFlags_AlwaysAutoResize
    | ImGuiWindowFlags_NoSavedSettings
    | ImGuiWindowFlags_NoInputs
    | ImGuiWindowFlags_NoFocusOnAppearing
    | ImGuiWindowFlags_NoBringToFrontOnFocus) as i32;
/// Returns the selected-row background, independent of category and status.
fn row_highlight() -> ImVec4_c {
    palette::highlight()
}

/// Draws the cached panel frame, heading, content, and status within display bounds.
unsafe fn draw_card(view: &Snapshot, display: ImVec2_c, scale: f32) {
    // A fixed-width card shows a bounded option window; never shrink text to
    // fit the entire catalog or horizontally scroll the gameplay overlay.
    let gap = 4.0 * scale;
    let [width, height] = view.appearance.panel_size(display.x, display.y);
    let font_scale = (display.y / 720.0).clamp(0.65, 3.0);
    igPushFont(std::ptr::null_mut(), view.appearance.text_size as f32 * font_scale);
    for (slot, value) in [
        (ImGuiCol_WindowBg, palette::surface(view.appearance.opacity as f32 / 100.0)),
        (ImGuiCol_Border, palette::border()),
        (ImGuiCol_Separator, palette::border()),
        (ImGuiCol_Text, palette::text()),
        (ImGuiCol_FrameBg, color(0.09, 0.12, 0.18, 1.0)),
        (ImGuiCol_PlotHistogram, { let (r, g, b) = view.appearance.accent(); color(r, g, b, 1.0) }),
        (ImGuiCol_TableRowBgAlt, color(0.12, 0.16, 0.23, 0.40)),
    ] {
        igPushStyleColor_Vec4(slot as _, value);
    }
    igPushStyleVar_Float(ImGuiStyleVar_WindowBorderSize as _, 1.0 * scale);
    igPushStyleVar_Float(ImGuiStyleVar_WindowRounding as _, 10.0 * scale);
    igPushStyleVar_Vec2(
        ImGuiStyleVar_WindowPadding as _,
        ImVec2_c {
            x: 10.0 * scale,
            y: 8.0 * scale,
        },
    );
    igPushStyleVar_Vec2(
        ImGuiStyleVar_ItemSpacing as _,
        ImVec2_c {
            x: gap,
            y: 3.0 * scale,
        },
    );
    let (mut position, pivot) = view.appearance.placement(display.x, display.y);
    position[0] = position[0].clamp(width * pivot[0], display.x - width * (1.0 - pivot[0]));
    position[1] = position[1].clamp(height * pivot[1], display.y - height * (1.0 - pivot[1]));
    igSetNextWindowPos(ImVec2_c { x: position[0], y: position[1] }, ImGuiCond_Always as _,
        ImVec2_c { x: pivot[0], y: pivot[1] });
    igSetNextWindowSize(ImVec2_c { x: width, y: height }, ImGuiCond_Always as _);
    if igBegin(
        c"##saved_options".as_ptr(),
        std::ptr::null_mut(),
        OVERLAY_FLAGS,
    ) {
        draw_card_contents(view, display, scale);
    }
    igEnd();
    igPopStyleVar(4);
    igPopStyleColor(7);
    igPopFont();
}

unsafe fn draw_toggle(label: &CStr, enabled: bool) {
    let mut displayed = enabled;
    igPushStyleColor_Vec4(ImGuiCol_CheckMark as _, palette::success());
    igCheckbox(label.as_ptr(), &mut displayed);
    igPopStyleColor(1);
    igSameLine(0.0, 6.0);
    igPushStyleColor_Vec4(ImGuiCol_Text as _, if enabled { palette::success() } else { palette::muted() });
    card_text(if enabled { c"ON" } else { c"OFF" });
    igPopStyleColor(1);
}

unsafe fn status_marker(label: &CStr, tint: ImVec4_c) {
    igPushStyleColor_Vec4(ImGuiCol_Text as _, tint);
    igBullet();
    igSameLine(0.0, 4.0);
    card_text(label);
    igPopStyleColor(1);
}

/// Draws cached heading/body/footer content using the supplied scale and display size.
unsafe fn draw_card_contents(view: &Snapshot, display: ImVec2_c, scale: f32) {
    let (r, g, b) = view.appearance.accent();
    igPushStyleColor_Vec4(ImGuiCol_Text as _, color(r, g, b, 1.0));
    card_text(if view.mode == 1 {
        c"KIRBY ASSIST / Recipe editor"
    } else if view.mode == 2 {
        c"KIRBY ASSIST / Recipe library"
    } else {
        c"KIRBY ASSIST / Settings"
    });
    igPopStyleColor(1);
    igPushStyleColor_Vec4(ImGuiCol_Text as _, palette::muted());
    if let Some(navigation) = &view.navigation {
        card_text(navigation);
    }
    igPopStyleColor(1);
    if view.browsing_without_fighter && view.appearance.show_help {
        igPushStyleColor_Vec4(ImGuiCol_Text as _, palette::warning());
        card_text(c"Profile browsing / No active fighter — playback disabled");
        igPopStyleColor(1);
    }
    if !view.lightweight && view.training_categories_active {
        igPushStyleColor_Vec4(ImGuiCol_Text as _, palette::muted());
        for (index, category) in view.categories.iter().enumerate()
            .filter(|(index, _)| *index == view.training_category as usize)
        {
            let selected = index == view.training_category as usize;
            igPushStyleColor_Vec4(ImGuiCol_Text as _, {
                let (r, g, b) = Snapshot::category_rgb(index as u8);
                if selected && view.training_tab_focus {
                    palette::focus()
                } else {
                    color(r, g, b, 1.0)
                }
            });
            card_text(category);
            igPopStyleColor(1);
        }
        igPopStyleColor(1);
        igPushStyleColor_Vec4(ImGuiCol_Text as _, palette::muted());
        if view.training_tab_focus {
            card_text(c"Left/Right: change category | B: return to options");
        } else {
            card_text(c"Hold L + D-pad: options / values | Release L: gameplay");
        }
        igPopStyleColor(1);
    }
    if view.category_controls && view.appearance.show_help {
        igPushStyleColor_Vec4(ImGuiCol_Text as _, palette::muted());
        card_text(if view.mode == 3 {
            c"Hold L + ZL/ZR: category | L + R + Up/Down: jump 8 settings"
        } else {
            c"Hold L + ZL/ZR: category | L + R + D-pad: jump 8"
        });
        igPopStyleColor(1);
    }
    igSeparator();
    if view.training_categories_active && view.training_category == MenuSelection::LOGS_CATEGORY
        && !view.training_tab_focus
    {
        card_text(c"L + A: record/pause | L + Up/Down: history");
        draw_toggle(c"Record locally", !view.logging_paused);
        status_marker(if view.logging_paused { c"Paused / retained RAM history" } else { c"Recording / RAM only" },
            if view.logging_paused { palette::muted() } else { palette::success() });
        let visible = igBeginChild_Str(
            c"##runtime_logs".as_ptr(), ImVec2_c { x: 0.0, y: 0.0 }, 0 as _,
            (ImGuiWindowFlags_NoInputs | ImGuiWindowFlags_NoScrollbar
                | ImGuiWindowFlags_NoBackground | ImGuiWindowFlags_NoSavedSettings) as _,
        );
        if visible {
            if igBeginTable(c"##log_rows".as_ptr(), 1,
                (ImGuiTableFlags_RowBg | ImGuiTableFlags_BordersInnerH) as _,
                ImVec2_c { x: 0.0, y: 0.0 }, 0.0)
            {
                let available = crate::logging::with_runtime_logs(view.logs_offset, |line| {
                    igTableNextRow(0, 0.0);
                    igTableNextColumn();
                    card_text(line);
                });
                if !available {
                    igTableNextRow(0, 0.0);
                    igTableNextColumn();
                    card_text(c"No runtime logs available (or logger busy)");
                }
                igEndTable();
            }
            igSetScrollHereY(1.0);
        }
        igEndChild();
        return;
    }
    if !view.editing_allowed && view.appearance.show_help {
        igPushStyleColor_Vec4(ImGuiCol_Text as _, palette::muted());
        card_text(c"Live assist choices | Recipe editing and saving: Training only");
        igPopStyleColor(1);
    }
    if super::save::busy() {
        igPushStyleColor_Vec4(ImGuiCol_Text as _, palette::warning());
        status_marker(c"Saving / keep Smash open", palette::warning());
        igPopStyleColor(1);
    }
    let columns = view.mode == 0 && !view.values.is_empty();
    if columns {
        igColumns(2, c"##menu_columns".as_ptr(), false);
        igSetColumnWidth(0, igGetWindowWidth() * 0.44);
    }
    draw_value_rows(view, scale);
    if columns { igNextColumn(); }
    for line in &view.header {
        igPushStyleColor_Vec4(ImGuiCol_Text as _, palette::action());
        card_text(line);
        igPopStyleColor(1);
    }
    if !view.body.is_empty() {
        draw_recipe_body(view, display, scale);
    }
    for line in &view.footer {
        status_marker(line, footer_tint(line));
    }
    if columns { igColumns(1, std::ptr::null(), false); }
}

/// Selects a footer tint based on the cached line's status prefix.
fn footer_tint(line: &CStr) -> ImVec4_c {
    let bytes = line.to_bytes();
    if bytes.starts_with(b"Save failed") || bytes.starts_with(b"Appearance save failed")
        || bytes.starts_with(b"Cannot start appearance save")
    {
        palette::error()
    } else if bytes.starts_with(b"Saved") || bytes.starts_with(b"Appearance saved") {
        palette::success()
    } else if bytes.starts_with(b"Unsaved") || bytes.starts_with(b"Earlier appearance saved") {
        palette::warning()
    } else {
        palette::muted()
    }
}

/// Draws cached selectable rows and updates focus only when its identity changes.
unsafe fn draw_value_rows(view: &Snapshot, scale: f32) {
    let (start, end, focus) = view.row_window();
    if let Some(context) = view.row_context.get(focus) {
        igPushStyleColor_Vec4(ImGuiCol_Text as _, palette::muted());
        card_text(context);
        igPopStyleColor(1);
    }
    if view.values.is_empty() { return; }
    let scroll_rows = view.mode == 0;
    let visible = !scroll_rows || igBeginChild_Str(
        c"##menu_values".as_ptr(),
        ImVec2_c { x: 0.0, y: igGetContentRegionAvail().y.max(24.0) },
        0 as _,
        (ImGuiWindowFlags_NoInputs | ImGuiWindowFlags_NoScrollbar
            | ImGuiWindowFlags_NoBackground | ImGuiWindowFlags_NoSavedSettings) as _,
    );
    if visible {
    // Editors retain the focused option; navigation shows neighboring options.
    for value in view.values[start..end]
        .iter()
        .filter(|v| view.mode == 0 || v.row == view.row)
    {
        if MenuSelection::page_link(value.row) {
            igSeparator();
        }
        let selected = value.row == view.row;
        if selected {
            draw_selected_row_backdrop(&value.line, scale, palette::focus());
        }
        igPushTextWrapPos(0.0);
        igPushStyleColor_Vec4(ImGuiCol_Text as _, if selected {
            let (r, g, b) = view.appearance.accent(); color(r, g, b, 1.0)
        } else { palette::text() });
        if let Some(enabled) = value.enabled {
            draw_toggle(&value.label, enabled);
        } else {
            card_text(&value.label);
            igIndent(12.0 * scale);
            igPushStyleColor_Vec4(ImGuiCol_Text as _, lightweight::value_tint(
                None, MenuSelection::page_link(value.row)));
            card_text(&value.value);
            igPopStyleColor(1);
            igUnindent(12.0 * scale);
        }
        igPopStyleColor(1);
        igSpacing();
        igPopTextWrapPos();
        if selected && scroll_rows { igSetScrollHereY(0.5); }
    }
    }
    if scroll_rows { igEndChild(); }
}

/// Tinted panel plus accent bar behind the focused row, sized to its wrapped text.
unsafe fn draw_selected_row_backdrop(line: &CStr, scale: f32, tint: ImVec4_c) {
    let p = igGetCursorScreenPos();
    let available = igGetContentRegionAvail().x.max(1.0);
    let height = igCalcTextSize(line.as_ptr(), std::ptr::null(), false, available).y;
    let draw = igGetWindowDrawList();
    ImDrawList_AddRectFilled(
        draw,
        ImVec2_c {
            x: p.x - 5.0 * scale,
            y: p.y - 2.0 * scale,
        },
        ImVec2_c {
            x: p.x + available + 5.0 * scale,
            y: p.y + height + 2.0 * scale,
        },
        igGetColorU32_Vec4(row_highlight()),
        5.0 * scale,
        0 as _,
    );
    ImDrawList_AddRectFilled(
        draw,
        ImVec2_c {
            x: p.x - 7.0 * scale,
            y: p.y - 1.0 * scale,
        },
        ImVec2_c {
            x: p.x - 5.0 * scale,
            y: p.y + height + 1.0 * scale,
        },
        igGetColorU32_Vec4(tint),
        1.0 * scale,
        0 as _,
    );
}

/// Numbered editor lines ("01 ...", optionally after the "> " cursor) start a new group.
fn is_recipe_title(line: &CStr) -> bool {
    let b = line.to_bytes();
    let b = b.strip_prefix(b"> ").unwrap_or(b);
    b.len() > 2 && b[0].is_ascii_digit() && b[1].is_ascii_digit()
}

/// The scrolling recipe-action list. Its height is whatever the footer leaves
/// of the screen budget, and it follows the focused line only when focus moved.
unsafe fn draw_recipe_body(view: &Snapshot, _display: ImVec2_c, scale: f32) {
    igSeparator();
    let wrap = (igGetContentRegionAvail().x - 8.0 * scale).max(1.0);
    let measure = |line: &CString| {
        igCalcTextSize(line.as_ptr(), std::ptr::null(), false, wrap).y + 5.0 * scale
    };
    let footer_height = view.footer.iter().map(&measure).sum::<f32>() + 12.0 * scale;
    let content_height = view
        .body
        .iter()
        .enumerate()
        .map(|(index, line)| {
            measure(line)
                + if matches!(view.body_widgets.get(index), Some(view::PanelWidget::Meter { .. })) {
                    igGetTextLineHeightWithSpacing()
                } else { 0.0 }
                + if is_recipe_title(line) {
                    7.0 * scale
                } else {
                    0.0
                }
        })
        .sum::<f32>()
        + 8.0 * scale;
    let budget = (igGetContentRegionAvail().y - footer_height - 8.0 * scale).max(24.0);
    let height = content_height.min(budget);
    let key = FocusKey {
        fighter: view.fighter,
        row: view.row,
        choice: view.choice,
        mode: view.mode,
        action: view.focus,
        revision: view.revision,
    };
    let changed = LAST_FOCUS.try_lock().ok().is_some_and(|mut previous| {
        let changed = *previous != Some(key);
        *previous = Some(key);
        changed
    });
    igPushStyleVar_Vec2(
        ImGuiStyleVar_WindowPadding as _,
        ImVec2_c {
            x: 4.0 * scale,
            y: 4.0 * scale,
        },
    );
    let shown = igBeginChild_Str(
        c"##recipe_actions".as_ptr(),
        ImVec2_c { x: 0.0, y: height },
        0 as _,
        (ImGuiWindowFlags_NoInputs
            | ImGuiWindowFlags_NoScrollbar
            | ImGuiWindowFlags_NoBackground
            | ImGuiWindowFlags_NoSavedSettings) as _,
    );
    if shown {
        if changed && view.focus.is_none() {
            igSetScrollY(0.0);
        }
        let structured = view.body_widgets.iter().any(|widget| !matches!(widget, view::PanelWidget::Text));
        let table = structured && igBeginTable(c"##setting_rows".as_ptr(), 1,
            (ImGuiTableFlags_RowBg | ImGuiTableFlags_BordersInnerH) as _,
            ImVec2_c { x: 0.0, y: 0.0 }, 0.0);
        for (i, line) in view.body.iter().enumerate() {
            igPushID_Int(i as i32);
            if table {
                igTableNextRow(0, 0.0);
                igTableNextColumn();
            }
            let is_title = is_recipe_title(line);
            if is_title {
                igSeparator();
            }
            let focused = view.focus == Some(i);
            let text_height = igCalcTextSize(line.as_ptr(), std::ptr::null(), false, wrap).y;
            let local_y = igGetCursorPosY();
            let top = igGetScrollY();
            let outside =
                local_y < top + 4.0 * scale || local_y + text_height > top + height - 4.0 * scale;
            if focused {
                let p = igGetCursorScreenPos();
                ImDrawList_AddRectFilled(
                    igGetWindowDrawList(),
                    ImVec2_c {
                        x: p.x - 2.0 * scale,
                        y: p.y - 1.0 * scale,
                    },
                    ImVec2_c {
                        x: p.x + igGetContentRegionAvail().x + 2.0 * scale,
                        y: p.y + text_height + 1.0 * scale,
                    },
                    igGetColorU32_Vec4(row_highlight()),
                    4.0 * scale,
                    0 as _,
                );
            }
            let tint = if focused {
                palette::focus()
            } else if is_title {
                palette::action()
            } else if view.mode == 0 {
                palette::muted()
            } else {
                palette::value()
            };
            igPushStyleColor_Vec4(ImGuiCol_Text as _, tint);
            match view.body_widgets.get(i) {
                Some(view::PanelWidget::Toggle { label, enabled }) => draw_toggle(label, *enabled),
                Some(view::PanelWidget::Meter { label, fraction, value }) => {
                    card_text(label);
                    igProgressBar(*fraction, ImVec2_c { x: -1.0, y: 0.0 }, value.as_ptr());
                }
                _ => card_text(line),
            }
            igPopStyleColor(1);
            if focused && outside {
                igSetScrollHereY(0.5);
            }
            igPopID();
        }
        if table { igEndTable(); }
    }
    igEndChild();
    igPopStyleVar(1);
    igSeparator();
}

/// Draws and expires a pending master-switch toast within the current display.
unsafe fn draw_master_toast(scale: f32, enabled: bool, display: ImVec2_c) {
    igSetNextWindowPos(
        ImVec2_c {
            x: display.x - 8.0 * scale,
            y: display.y - 6.0 * scale,
        },
        ImGuiCond_Always as _,
        ImVec2_c { x: 1.0, y: 1.0 },
    );
    igPushFont(std::ptr::null_mut(), 11.0 * scale);
    igPushStyleColor_Vec4(
        ImGuiCol_Text as _,
        if enabled {
            palette::success()
        } else {
            palette::muted()
        },
    );
    if igBegin(
        c"##kirby_assist_master".as_ptr(),
        std::ptr::null_mut(),
        OVERLAY_FLAGS | ImGuiWindowFlags_NoBackground as i32,
    ) {
        igTextUnformatted(
            if enabled {
                c"Kirby Assist: ON".as_ptr()
            } else {
                c"Kirby Assist: OFF".as_ptr()
            },
            std::ptr::null(),
        );
    }
    igEnd();
    igPopStyleColor(1);
    igPopFont();
}
/// Registers the ImGui setup and draw callbacks when the feature is enabled.
pub(super) fn install() {
    imgui_api::imgui_setup_context(setup);
    imgui_api::imgui_smash_add_on_draw_frame(draw as *const std::ffi::c_void);
    let _ = std::thread::Builder::new()
        .name("kirby-menu-input".into())
        .spawn(|| loop {
            std::thread::sleep(Duration::from_millis(16));
            unsafe { poll_scene_menu(); }
        });
}
