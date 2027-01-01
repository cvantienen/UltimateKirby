//! Menu and input-only policies. The reader owns all native hooks.
// Use only at startup or on workers, never while processing controller reports.
macro_rules! skyline_log {
    ($($arg:tt)*) => {{
        println!($($arg)*);
    }};
}

mod config;
mod live_editor;
mod evaluate;
mod mapper;
use evaluate::refresh_selected_fighter;
use game::{attack_sources, controller, observations};
use runtime::master_switch;
use kirby_assist_core::bridge::tech_types as tech;
/// Owns runtime gates and local-session teardown.
mod runtime;
/// Manages in-game settings state and saved menu interactions.
pub(crate) mod settings_menu;
/// Stores callback-shared session and policy state.
mod state;
/// Coordinates Training Modpack input handoff and passthrough state.
mod training;

use config::load_config;
use controller::{selected_controller, trace, ControllerRestore, MappedInputs};
use kirby_assist_core::assistance::controller::action_owner::{ActionOwnership, Intent, Owner};

use state::{MapperPublication, State};

use crate::reader_client as game;
use kirby_assist_core::assistance::survival::combat_assist::{SdiContext, SdiState};

use kirby_assist_core::assistance::ledge_trap::LedgeTrap;
use kirby_assist_core::assistance::ledge_trump::LedgeTrump;
use kirby_assist_core::assistance::survival::tech_input::{TechInput, TechOutput};
use kirby_assist_core::config::settings::AssistSettings;
use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;
use kirby_assist_core::fighters::kirby as kirby_followups;
use kirby_assist_core::live_input::{LiveConfig as Config, RawAutoControls};
use kirby_assist_core::manual_controls::{
    DashPivotAssist, ManualContext, ManualOverlay, TurboState, TURBO_TRIGGER,
};
use kirby_assist_core::runtime::session::{MatchSession, SessionTicket};
use kirby_assist_core::shared::native_input::{MAPPER_PLUS, MAPPER_ZR};
use kirby_assist_core::shared::observations::gameplay::ControllerOutput;
use kirby_assist_core::shared::timing::AnimationClock;

use std::{
    ffi::c_void,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex, OnceLock,
    },
    time::{Duration, Instant},
};

static MAPPING_CALLBACK: AtomicBool = AtomicBool::new(false);

/// Marks controller passthrough while the training mod owns input.
static TRAINING_PASSTHROUGH: AtomicBool = AtomicBool::new(false);
/// Distinguishes modal-menu handoff from ordinary training shortcuts.
static TRAINING_MODAL_HANDOFF: AtomicBool = AtomicBool::new(false);
// Startup config authorizes the plugin installation. This runtime gate can be
// disabled with Plus+Minus in battle; reactivation waits for the match to end.
// An independent HID monitor stays alive while all features are disabled.
/// Master local runtime gate; activation is restricted to outside battle.
static RUNTIME_ENABLED: AtomicBool = AtomicBool::new(true);
/// Latches whether native observations indicate an active match/intro.
static MASTER_IN_MATCH: AtomicBool = AtomicBool::new(false);
/// Requests a one-shot master-player presence update.
static MASTER_PULSE_REQUESTED: AtomicBool = AtomicBool::new(true);
/// Recent master menu/match presence used to conservatively lock toggles.
static MASTER_PRESENCE: Mutex<kirby_assist_core::runtime::session::MenuPresence> =
    Mutex::new(kirby_assist_core::runtime::session::MenuPresence::new());

/// Refreshes the conservative match lock from Ready-Go and recent presence.
unsafe fn refresh_master_match_lock(ready_go: Option<bool>) {
    // Paused matches retain GO; intro callbacks supply a short conservative
    // lease before GO. No assist observation/state is required while OFF.
    let presence_is_recent = MASTER_PRESENCE
        .try_lock()
        .map_or(true, |presence| presence.fresh(Instant::now()));
    let ready = ready_go;
    let match_is_active =
        kirby_assist_core::runtime::session::master_locked(ready, presence_is_recent);
    MASTER_IN_MATCH.store(match_is_active, Ordering::Release);
}
// OnceLock publishes one immutable startup config. The Mutex protects mutable
// controller/policy history shared by callbacks; never call game APIs while
// holding it, since a native call can re-enter another hooked function.
/// Immutable boxed startup configuration published once.
pub(crate) static CONFIG: OnceLock<Box<Config>> = OnceLock::new();
/// Immutable validated fighter-profile catalog.
static PROFILES: OnceLock<FighterProfiles> = OnceLock::new();
/// Mutex-protected sequence library, updated only by explicit saves.
static SEQUENCES: OnceLock<Mutex<kirby_assist_core::sequence_config::SequenceLibrary>> =
    OnceLock::new();
// STATE.lock() yields a guard. Rust releases the lock when the guard leaves
// its scope (`}`); explicit small scopes below let us copy values, unlock, query
// the game, then lock again to publish results. `if let Ok` skips poisoned locks
// instead of panicking inside a native callback.
/// Protects mutable callback-shared session and policy state.
static STATE: Mutex<State> = Mutex::new(State::new());
// Only a freshly revalidated selected-controller route may authorize gameplay,
/// Indicates that a fresh selected-controller route authorizes local work.
static LOCAL_PARTICIPANT: AtomicBool = AtomicBool::new(false);
pub(crate) use runtime::feature_activity_allowed;
// Same-update proposals also have a wall-clock timeout. A timestamp alone
// never authorizes replay into a later selected-controller update.
/// Maximum age of a published input request before it expires.
use kirby_assist_core::shared::observations::observation::SNAPSHOT_LIFETIME as REQUEST_LIFETIME;
// A longer gap between valid fighter observations marks a loading transition,
// even when the manager singleton stays allocated across online scenes.
/// Maximum accepted gap between observations in one session.
use kirby_assist_core::runtime::session::SESSION_OBSERVATION_GAP;
// Online scheduling may separate controller sampling from fighter callbacks.
// Proposals still require a current evaluation and expire at 35 ms.
/// Maximum age of a controller sample retained for session state.
const CONTROLLER_SAMPLE_LIFETIME: Duration = Duration::from_millis(250);
/// Resolution copies small typed values; no JSON parsing or file I/O occurs here.
/// Resolves the selected fighter's profile settings over the supplied defaults.
fn settings_for_fighter(kind: Option<i32>, base: AssistSettings) -> AssistSettings {
    PROFILES.get().map_or(
        AssistSettings {
            enabled: false,
            ..base
        },
        |profiles| profiles.settings_for_fighter(kind, base),
    )
}

/// Acquires a live match ticket for the current session,
/// if available. Returns `None` if the ticket cannot be acquired.
/// Expires stale match state before requesting a fresh session ticket.
unsafe fn live_match_ticket() -> Option<SessionTicket> {
    let mut state = STATE.try_lock().ok()?;
    if state
        .delivery
        .request_seen
        .or(state.delivery.missed_at)
        .is_some_and(|seen| seen.elapsed() >= SESSION_OBSERVATION_GAP)
    {
        state.update_match(false);
    }
    state.update_match(true)
}
static LIVE_EXECUTION: AtomicBool = AtomicBool::new(false);

#[inline(never)]
fn passive_execution() -> bool {
    !LIVE_EXECUTION.load(Ordering::Acquire)
}

unsafe extern "C" fn map_controls(
    index: i32,
    wrapper: *mut c_void,
    output: *mut c_void,
    baseline: *const crate::api::Baseline,
    original: crate::api::Original,
    ctx: *mut c_void,
    pad: *mut c_void,
) {
    let Some(_guard) = controller::CallbackGuard::acquire(&MAPPING_CALLBACK) else {
        original(ctx);
        return;
    };
    let Some(base) = baseline.as_ref() else {
        original(ctx);
        return;
    };
    let _lease = game::Lease::enter(*base);
    if MASTER_PULSE_REQUESTED.swap(false, Ordering::Relaxed) {
        let ready = observations::battle_menu_ready_go();
        settings_menu::observe_scene(ready, game::is_training_mode());
        if ready == Some(true) || base.intro != 0 {
            if let Ok(mut presence) = MASTER_PRESENCE.try_lock() {
                presence.observe(Instant::now());
            }
        }
        refresh_master_match_lock(ready);
    }
    let trace = CONFIG.get().is_some_and(|c| c.decision_trace_enabled);
    let timing = trace.then(Instant::now);
    let sampled =
        game::complete() && !passive_execution() && RUNTIME_ENABLED.load(Ordering::Acquire);
    let report = wrapper.cast::<controller::Controller>();
    let physical = report.as_ref().copied();
    let poll = mapper::prepare_poll(wrapper, index, output, sampled);
    let flags = match &poll {
        mapper::Poll::Pass => 0,
        mapper::Poll::Menu(_) => 1,
        mapper::Poll::Assist(..) => 2,
    };
    let restore = physical.filter(|before| {
        !pad.is_null() && controller::submit_input(index, before, &*report, flags)
    });
    let start = timing.map(|_| Instant::now());
    if restore.is_some() { controller::apply_input(pad, &*report); }
    original(ctx);
    if let Some(before) = restore { controller::apply_input(pad, &before); }
    let elapsed = start.map_or(Duration::ZERO, |start| start.elapsed());
    poll.finish(output, index);
    record_mapper_latency(timing, elapsed);
}

fn assist_report() -> Option<kirby_assist_core::shared::reliability::AssistReport> {
    let state = STATE.try_lock().ok()?;
    let mut report = state.delivery.trace.report(state.delivery.latency);
    let inactive = if !RUNTIME_ENABLED.load(Ordering::Acquire) {
        Some("Assistance disabled")
    } else if state.presentation.settings_menu.as_ref().is_some_and(|menu| menu.assistance_off()) {
        Some("Assistance off - menu and telemetry only")
    } else if !CONFIG.get().is_some_and(|config| config.controls.enabled) {
        Some("Assistance disabled in settings")
    } else if passive_execution() {
        Some("Assistance unavailable")
    } else if TRAINING_PASSTHROUGH.load(Ordering::Acquire) {
        Some("Training passthrough")
    } else if !LOCAL_PARTICIPANT.load(Ordering::Acquire) {
        Some("Waiting for local fighter")
    } else {
        None
    };
    if let Some(reason) = inactive {
        report.pending_action = None;
        report.binding_status = Some(reason);
        report.mode_status = Some(reason);
        return Some(report);
    }
    report.active_owner = state.delivery.action_owner.current_owner();
    report.binding_status = Some(state.presentation.settings_menu.as_ref().map_or(
        "Waiting for controller",
        settings_menu::SettingsMenu::binding_status,
    ));
    report.mode_status = Some(
        if !state.delivery.raw_connected || state.session_route.fighter_kind.is_none() {
            "Waiting for local fighter"
        } else if !state
            .delivery
            .request_seen
            .is_some_and(|seen| seen.elapsed() < REQUEST_LIFETIME)
        {
            "Waiting for fresh observations"
        } else {
            state
                .delivery
                .action_owner
                .status(state.delivery.raw_buttons)
        },
    );
    report.sample_age_ms = state
        .delivery
        .request_seen
        .map(|seen| seen.elapsed().as_millis() as u64);
    Some(report)
}

fn record_mapper_latency(start: Option<Instant>, native_elapsed: Duration) {
    if let Some(start) = start {
        let us = start
            .elapsed()
            .saturating_sub(native_elapsed)
            .as_micros()
            .min(u128::from(u64::MAX)) as u64;
        if let Ok(mut state) = STATE.try_lock() {
            state.delivery.latency.observe(us);
        }
    }
}

// Publish only the existing box pointer on the small native loader stack.
// Expanded button slots must not create config-sized OnceLock move frames.
#[inline(never)]
/// Publishes the boxed immutable configuration without moving its contents.
fn publish_startup_config(config: Box<Config>) {
    let _ = CONFIG.set(config);
}

fn initialize_configuration() -> Result<(), String> {
    let (config, profiles, sequences) = load_config()?;
    publish_startup_config(config);
    CONFIG
        .get()
        .ok_or_else(|| "Configuration publication failed".to_owned())?;
    let _ = PROFILES.set(profiles);
    let _ = SEQUENCES.set(Mutex::new(sequences));
    Ok(())
}

fn connect_reader(info: &skyline::nro::NroInfo<'_>) {
    if info.name != "common" || game::SERVICE.get().is_some() {
        return;
    }
    let Some(config) = CONFIG.get() else { return };
    let mut address = 0usize;
    unsafe {
        if skyline::nn::ro::LookupSymbol(&mut address, crate::api::MAPPER_SYMBOL.as_ptr().cast()) != 0
            || address == 0 || address % 4 != 0
        {
            MASTER_IN_MATCH.store(false, Ordering::Release);
            skyline_log!("[kirby_assist] matching Game Reader not found; menu only");
            return;
        }
        let subscribe: crate::api::Subscribe = std::mem::transmute(address);
        let Some(service) = subscribe(crate::api::VERSION, map_controls) else {
            MASTER_IN_MATCH.store(false, Ordering::Release);
            skyline_log!("[kirby_assist] Game Reader subscription rejected; menu only");
            return;
        };
        if game::SERVICE.set(service).is_ok() {
            LIVE_EXECUTION.store(config.controls.enabled, Ordering::Release);
        }
    }
}

pub fn install() {
    if let Err(error) = initialize_configuration() {
        skyline_log!("[kirby_assist] configuration failed: {error}");
        return;
    }
    MASTER_IN_MATCH.store(true, Ordering::Release);
    if let Err(error) = skyline::nro::add_hook(connect_reader) {
        MASTER_IN_MATCH.store(false, Ordering::Release);
        skyline_log!("[kirby_assist] reader registration failed; menu only: {error}");
    }
    settings_menu::install();
    master_switch::install();
    skyline_log!("[kirby_assist] menu ready; awaiting Game Reader");
}
