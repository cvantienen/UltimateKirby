//! Switch integration: observe fighter state on the game thread, publish button
//! requests, then overlay raw controller memory before mapping. No status writes.
//!
//! Separate callbacks, with an explicit gameplay/loading fence:
//! 1. The mapper records physical input for the selected local controller.
//! 2. Fighter command callbacks publish scene presence and independent recorder
//!    observations without changing the game's command flags.
//! 3. The mapper captures a validated native snapshot, binds the selected local
//!    controller, evaluates copied facts, maps the overlay, then restores physical
//!    inputs. Status-changing or unavailable local observations authorize no assist.
//!
//! Extension points: add game observations in `observation::observe_fighter`,
//! logical tools in the core, and verified button translations in
//! `native_input.rs`. Defining a Scenario alone does not make the live
//! integration detect or output it.
//! Technical: Owns startup sequencing, shared runtime gates, and the native hook
//! orchestration that connects observations to controller mapping.
//! Plain English: This is the bridge between Smash's callbacks and the helper
//! modules that decide what buttons to send.

// Keep hook/session orchestration here; native layouts and read-only queries
// live in children. `pub(super)` exposes a helper only to this module's family.
// Keep these child declarations together so the integration's file layout is
// visible before its imports and runtime implementation.
/// Tracks bounded copied IDs for attacks that may be projectiles.
#[path = "game_reader/adapters/attack_sources.rs"]
mod attack_sources;
/// Loads and validates startup configuration before hook installation.
#[path = "live/session/config.rs"]
mod config;
/// Defines the native controller layout and mapper restoration helpers.
pub(crate) use crate::game_reader::controller;
/// Cohesive read-only counter and reflection adapters over shared attack geometry.
#[path = "game_reader/adapters/defense.rs"]
mod defense;
use defense::{counter, reflect};
/// Builds cached blast-zone and trajectory observations during damage stop.
#[path = "game_reader/adapters/damage.rs"]
mod damage;
/// Caches copied native facts for one synchronous observation.
#[path = "game_reader/reads/frame.rs"]
mod frame;
/// Converts copied native attack geometry for shared defense observations.
#[path = "game_reader/adapters/hitboxes.rs"]
mod hitboxes;
/// Adapts Kirby observations to trip and forward-air follow-up policies.
#[path = "live/fighters/kirby_followups.rs"]
mod kirby_followups;
/// Contains pinned native parameter-table and key identifiers.
pub(crate) mod native_params {
    /// Native ground-braking parameter key.
    pub(crate) const PARAM_GROUND_BRAKE: u64 = 0x0c8cc9db76;
    /// Native vertical air-acceleration parameter key.
    pub(crate) const PARAM_AIR_ACCEL_Y: u64 = 0xba18057d9;
    /// Native stable vertical air-speed parameter key.
    pub(crate) const PARAM_AIR_SPEED_Y_STABLE: u64 = 0x12ec5626fe;
    /// Native damage-fly-top gravity parameter key.
    pub(super) const PARAM_DAMAGE_FLY_TOP_GRAVITY: u64 = 0x1a58828323;
    /// Native damage-fly-top terminal-speed parameter key.
    pub(super) const PARAM_DAMAGE_FLY_TOP_TERMINAL_SPEED: u64 = 0x1d71e21b0b;
}
/// Supplies mapper callback admission and temporary input overlays.
mod mapper;
#[path = "live/session/master_switch.rs"]
mod master_switch;
/// Coordinates full fighter observation and policy publication.
#[path = "game_reader/acquisition/mod.rs"]
mod observation;
mod reader_refresh {
    use super::*;
    pub(crate) unsafe fn refresh_selected_fighter(index: i32) {
        if !(0..kirby_assist_core::shared::native_input::MAPPER_SLOT_COUNT).contains(&index) {
            return;
        }
        let candidate = STATE.try_lock().ok().and_then(|state| {
            (state.session_route.mapping_index == Some(index))
                .then_some(state.session_route.human_routes[index as usize])
                .flatten()
                .filter(|(_, seen)| seen.elapsed() < SESSION_OBSERVATION_GAP)
                .map(|(id, _)| id)
        });
        let Some(id) = candidate else {
            return;
        };
        let object = if game::is_active(id) {
            game::module_accessor(id)
        } else {
            std::ptr::null_mut()
        };
        let valid_route = game::object_pointer_aligned(object)
            && game::battle_object_id(object) == id
            && controller_index(object.cast()) == Some(index)
            && human_fighter(object);
        if valid_route {
            observation::observe_fighter(object, false);
        } else if let Ok(mut state) = STATE.try_lock() {
            if state.session_route.mapping_index == Some(index) {
                LOCAL_PARTICIPANT.store(false, Ordering::Release);
                attack_sources::clear();
                state.cancel();
                state.session_route.associated_object = None;
                state.session_route.human_routes[index as usize] = None;
            }
        }
    }
}
pub(crate) use reader_refresh::refresh_selected_fighter;
/// Implements bounded read-only native queries for fighters and stage geometry.
#[path = "game_reader/reads/mod.rs"]
pub(crate) mod observations;
/// Owns runtime gates and local-session teardown.
#[path = "live/session/runtime.rs"]
mod runtime;
/// Manages in-game settings state and saved menu interactions.
pub(crate) mod settings_menu;
/// Stores callback-shared session and policy state.
#[path = "live/session/state.rs"]
mod state;
/// Reads native passive-transition eligibility for frame-by-frame auto-tech.
#[path = "game_reader/adapters/tech.rs"]
mod tech;
/// Coordinates Training Modpack input handoff and passthrough state.
#[path = "live/session/training.rs"]
mod training;
#[cfg(feature = "training-trace")]
mod training_trace;

use config::load_config;
use controller::{selected_controller, trace, ControllerRestore, MappedInputs};
use kirby_assist_core::shared::controller::action_owner::ActionOwnership;
use kirby_assist_core::shared::controller::action_owner::Intent;
use kirby_assist_core::shared::controller::action_owner::Owner;
use observations::{combat_targets, human_fighter, nearest_ledge_opponent};

use state::State;
use tech::assess_tech;

use crate::game_reader as game;
use kirby_assist_core::shared::survival::combat_assist::SdiContext;
use kirby_assist_core::shared::survival::combat_assist::SdiState;

use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;
use kirby_assist_core::shared::observations::gameplay::ControllerOutput;
use kirby_assist_core::shared::observations::gameplay::GameplayContext;
use kirby_assist_core::policies::ledge_trap::LedgeTrap;
use kirby_assist_core::policies::ledge_trump::nearest_floor_edge;
use kirby_assist_core::policies::ledge_trump::LedgeTrump;
use kirby_assist_core::live_input::{
    mapper_hook::mapper_offset, LiveConfig as Config, RawAutoControls,
};
use kirby_assist_core::manual_controls::{
    turbo_movement_allowed, DashPivotAssist,
    ManualContext, ManualOverlay, TurboState, TURBO_TRIGGER,
};
use crate::game_reader::controller_index;
use kirby_assist_core::shared::native_input::MAPPER_L;
use kirby_assist_core::shared::native_input::MAPPER_PLUS;
use kirby_assist_core::shared::native_input::MAPPER_ZR;
use kirby_assist_core::runtime::session::MatchSession;
use kirby_assist_core::runtime::session::SessionTicket;
use kirby_assist_core::config::settings::AssistSettings;
use kirby_assist_core::shared::survival::tech_input::TechInput;
use kirby_assist_core::shared::survival::tech_input::TechOutput;
use kirby_assist_core::shared::timing::AnimationClock;
use skyline::hooks::{getRegionAddress, Region};
use std::{
    ffi::c_void,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Mutex, OnceLock,
    },
    time::{Duration, Instant},
};

// The instruction sequence and FIM ABI come from UltimateTrainingModpack
// revision 077a8e43b11d1f61ce57169156fb82e92e784c79, common/offsets.rs.
// Never fall back to a hard-coded address on a different executable.
// Recognition lives in the host-testable mapper_hook module, including the
// known Skyline entry patches. Resolve once; install after plugin startup.
/// One-shot gate for installing the native mapper hook.
static MAPPER_INSTALLED: AtomicBool = AtomicBool::new(false);
static MAPPING_CALLBACK: AtomicBool = AtomicBool::new(false);
static COMMAND_CALLBACK: AtomicBool = AtomicBool::new(false);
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
fn refresh_master_match_lock(ready_go: Option<bool>) {
    // Paused matches retain GO; intro callbacks supply a short conservative
    // lease before GO. No assist observation/state is required while OFF.
    let presence_is_recent = MASTER_PRESENCE
        .try_lock()
        .map_or(true, |presence| presence.fresh(Instant::now()));
    let match_is_active = ready_go == Some(true) || presence_is_recent;
    MASTER_IN_MATCH.store(match_is_active, Ordering::Release);
}
// OnceLock publishes one immutable startup config. The Mutex protects mutable
// controller/policy history shared by callbacks; never call game APIs while
// holding it, since a native call can re-enter another hooked function.
/// Resolved executable offset for the supported native mapper hook.
static MAPPING_OFFSET: AtomicUsize = AtomicUsize::new(0);
/// Prevents repeated logs for an unavailable route.
/// Resolved native fighter-manager slot/address value.
static MANAGER_SLOT: AtomicUsize = AtomicUsize::new(0);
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
const SESSION_OBSERVATION_GAP: Duration = Duration::from_millis(250);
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
        .delivery.request_seen
        .is_some_and(|seen| seen.elapsed() >= SESSION_OBSERVATION_GAP)
    {
        state.update_match(false);
    }
    state.update_match(true)
}
static DIAGNOSTIC_LIVE_EXECUTION: AtomicBool = AtomicBool::new(false);

#[inline(never)]
fn passive_execution() -> bool {
    !std::hint::black_box(&DIAGNOSTIC_LIVE_EXECUTION).load(Ordering::Acquire)
}

// Overlay physical button words before the original mapping function. This
// works whether the SDK uses single-state or bulk HID reads; no HID hook is
// required. Restore the physical structure after mapping to avoid feedback.
#[skyline::hook(offset = MAPPING_OFFSET.load(Ordering::Relaxed))]
/// Temporarily overlays accepted assistance on native controller data,
/// chains the mapper, then restores physical state.
/// # Safety
/// Native arguments must match the pinned mapper ABI (ABI stands for Application Binary Interface) and point to live mapping data.
unsafe fn map_controls(
    mappings: *mut c_void,
    index: i32,
    output: *mut c_void,
    wrapper: *mut c_void,
    arg: bool,
) {
    let Some(_callback_guard) = controller::CallbackGuard::acquire(&MAPPING_CALLBACK) else {
        original!()(mappings, index, output, wrapper, arg);
        return;
    };
    if COMMAND_CALLBACK.load(Ordering::Acquire) {
        original!()(mappings, index, output, wrapper, arg);
        return;
    }
    let timing = CONFIG.get().is_some_and(|config| config.decision_trace_enabled)
        .then(Instant::now);
    let mut reader = game::Reader::new();
    game::recording_pulse(true, &mut reader);
    let capture = game::controller_capture::begin(wrapper, index, output);
    if passive_execution() {
        static FIRST_CALL: AtomicBool = AtomicBool::new(false);
        let first = !FIRST_CALL.swap(true, Ordering::Relaxed);
        if first {
            println!("[kirby_assist] DIAGNOSTIC mapper: first invocation; calling original");
        }
        let restore = mapper::prepare_standalone_menu(wrapper, index);
        let native_start = timing.map(|_| Instant::now());
        original!()(mappings, index, output, wrapper, arg);
        let native_elapsed = native_start.map_or(Duration::ZERO, |start| start.elapsed());
        if let Some(saved) = restore { saved.restore(); }
        if first {
            println!("[kirby_assist] DIAGNOSTIC mapper: first original call completed");
        }
        drop(capture);
        record_mapper_latency(timing, native_elapsed);
        return;
    }
    let native_elapsed;
    {
        let sample = if RUNTIME_ENABLED.load(Ordering::Acquire)
            && CONFIG.get().is_some_and(|config| config.controls.enabled)
        {
            game::sample_mapper(wrapper, index, &mut reader)
        } else {
            None
        };
        let _sample_lease = game::SampleLease::install(sample);
        let _capture_lease = game::queries::CaptureLease::acquire();
        #[cfg(feature = "training-trace")]
        let mut trace = training_trace::PollTrace::begin(wrapper, index, sample.as_ref());
        let poll = mapper::prepare_poll(wrapper, index, output, sample.is_some());
        #[cfg(feature = "training-trace")]
        if let Some(trace) = trace.as_mut() {
            trace.submitted(&poll, sample.as_ref());
        }
        let native_start = timing.map(|_| Instant::now());
        original!()(mappings, index, output, wrapper, arg);
        native_elapsed = native_start.map_or(Duration::ZERO, |start| start.elapsed());
        poll.finish(output, index);
        #[cfg(feature = "training-trace")]
        if let Some(trace) = trace {
            trace.finish(output);
        }
    }
    drop(capture);
    record_mapper_latency(timing, native_elapsed);
}

fn assist_report() -> Option<kirby_assist_core::shared::reliability::AssistReport> {
    let state = STATE.try_lock().ok()?;
    let mut report = state.delivery.trace.report(state.delivery.latency);
    report.active_owner = state.delivery.action_owner.current_owner();
    report.binding_status = Some(if !RUNTIME_ENABLED.load(Ordering::Acquire) {
        "Assistance disabled"
    } else if TRAINING_PASSTHROUGH.load(Ordering::Acquire) {
        "Training passthrough"
    } else if !LOCAL_PARTICIPANT.load(Ordering::Acquire) {
        "Waiting for local fighter"
    } else {
        state.presentation.settings_menu.as_ref()
            .map_or("Waiting for controller", settings_menu::SettingsMenu::binding_status)
    });
    report.sample_age_ms = state.delivery.request_seen.map(|seen| seen.elapsed().as_millis() as u64);
    Some(report)
}

fn record_mapper_latency(start: Option<Instant>, native_elapsed: Duration) {
    if let Some(start) = start {
        let elapsed = start.elapsed().saturating_sub(native_elapsed);
        if let Ok(mut state) = STATE.try_lock() {
            state.delivery.latency.observe(elapsed.as_micros().min(u128::from(u64::MAX)) as u64);
        }
    }
}

// Exported ControlModule symbol, ABI checked against pinned skyline-smash.
// Category 0 is FIGHTER_PAD_COMMAND_CATEGORY1. This observes game state only:
// it returns the game's flags unchanged and never ORs command/action flags.
#[skyline::hook(replace = game_command_flags)]
/// Chains the native command-flag function and observes eligible fighter callbacks.
/// # Safety
/// `object` must follow the native command callback ABI; the trampoline must be valid.
unsafe fn observe_commands(object: *mut game::Object, category: i32) -> i32 {
    static FIRST_CALL: AtomicBool = AtomicBool::new(false);
    let first = !FIRST_CALL.swap(true, Ordering::Relaxed);
    let callback_guard = controller::CallbackGuard::acquire(&COMMAND_CALLBACK);
    if first {
        println!("[kirby_assist] boot: command callback entered; calling original");
    }
    let flags = original!()(object, category);
    if first {
        println!("[kirby_assist] boot: command original returned; category={category}");
    }
    if callback_guard.is_none()
        || MAPPING_CALLBACK.load(Ordering::Acquire)
        || category != 0
        || !game::object_pointer_aligned(object)
    {
        return flags;
    }
    let id = game::battle_object_id(object);
    if id >> 28 != kirby_assist_core::shared::observations::battle_objects::OBJECT_CATEGORY_FIGHTER
        || !game::is_active(id)
        || game::module_accessor(id) != object
    {
        return flags;
    }
    static FIRST_FIGHTER: AtomicBool = AtomicBool::new(false);
    let first_fighter = !FIRST_FIGHTER.swap(true, Ordering::Relaxed);
    if first_fighter {
        println!("[kirby_assist] boot: validated fighter; presence observation begin");
    }
    if CONFIG.get().is_some_and(|config| !startup_systems(config).2) {
        MASTER_PULSE_REQUESTED.store(true, Ordering::Relaxed);
    }
    if game::recording_enabled() {
        game::recording_pulse(false, &mut game::Reader::new());
    }
    observe_master_presence(object);
    if first_fighter {
        println!("[kirby_assist] boot: presence observation returned");
    }
    if first_fighter {
        println!("[kirby_assist] boot: command callback completed");
    }
    flags
}

/// Observes the presence of the master player, updating internal state and timestamps as necessary.
unsafe fn observe_master_presence(object: *mut game::Object) {
    if !MASTER_PULSE_REQUESTED.swap(false, Ordering::Relaxed) {
        return;
    }
    static FIRST_PULSE: AtomicBool = AtomicBool::new(false);
    let first = !FIRST_PULSE.swap(true, Ordering::Relaxed);
    let ready = observations::battle_menu_ready_go();
    settings_menu::observe_scene(ready, game::is_training_mode());
    if first {
        println!("[kirby_assist] boot: presence scene queries returned");
    }
    if ready == Some(true)
        || ready == Some(false)
            && game::scene_status(object) == kirby_assist_core::fighters::native_states::status::ENTRY
    {
        if let Ok(mut presence) = MASTER_PRESENCE.try_lock() {
            presence.observe(Instant::now());
        }
    }
    refresh_master_match_lock(ready);
}
/// Installs the control mapper hook if the necessary conditions are met, ensuring it is only installed once.
unsafe fn install_mapper_if_ready() {
    if MAPPING_OFFSET.load(Ordering::Relaxed) != 0 && !MAPPER_INSTALLED.swap(true, Ordering::AcqRel)
    {
        println!("[kirby_assist] startup: live mapper installation begin");
        skyline::install_hook!(map_controls);
        println!("[kirby_assist] startup: live mapper installation returned");
        if let Some(config) = CONFIG.get() {
            let (_, _, _, recorder, tracking) = startup_systems(config);
            let assist = tracking && (!passive_execution() || cfg!(feature = "diagnostic"));
            if assist || recorder && config.battle_log_enabled {
                install_attack_tracking(assist);
            }
        }
    }
}
unsafe fn install_attack_tracking(assist: bool) {
    static INSTALLED: AtomicBool = AtomicBool::new(false);
    if !INSTALLED.swap(true, Ordering::AcqRel) {
        attack_sources::install(assist);
        println!("[kirby_assist] startup: ATTACK hook installation returned");
    }
}

use game::game_command_flags;
// Publish only the existing box pointer on the small native loader stack.
// Expanded button slots must not create config-sized OnceLock move frames.
#[inline(never)]
/// Publishes the boxed immutable configuration without moving its contents.
fn publish_startup_config(config: Box<Config>) {
    let _ = CONFIG.set(config);
}

fn initialize_configuration() -> Result<(), String> {
    #[cfg(feature = "diagnostic")]
    println!("[kirby_assist] DIAGNOSTIC config: configuration worker begin");
    let (config, profiles, sequences) = load_config()?;
    #[cfg(feature = "diagnostic")]
    println!("[kirby_assist] DIAGNOSTIC config: configuration worker completed");
    publish_startup_config(config);
    CONFIG.get().ok_or_else(|| "Configuration publication failed".to_owned())?;
    let _ = PROFILES.set(profiles);
    for (&kind, tuning) in &sequences.tuning {
        kirby_assist_core::fighters::fighter_data::publish_reach(kind, Some(tuning));
    }
    let _ = SEQUENCES.set(Mutex::new(sequences));
    #[cfg(feature = "diagnostic")]
    println!("[kirby_assist] DIAGNOSTIC config: initialization completed");
    Ok(())
}

unsafe fn resolve_battle_startup() -> Result<(), &'static str> {
    let start = getRegionAddress(Region::Text) as usize;
    let end = getRegionAddress(Region::Rodata) as usize;
    if start == 0 || end <= start {
        return Err("Executable text region unavailable");
    }
    // Build a borrowed view of executable bytes for the signature scan.
    // No instructions are changed by this read; Skyline installs the hooks
    // only after the unique match and manager lookup both succeed below.
    let text = game::executable_bytes(start, end);
    let Some(offset) = mapper_offset(text) else {
        return Err("Mapper signature missing or ambiguous");
    };
    let mut slot = 0usize;
    let result = skyline::nn::ro::LookupSymbol(
        &mut slot,
        c"_ZN3lib9SingletonIN3app14FighterManagerEE9instance_E"
            .as_ptr()
            .cast(),
    );
    if result != 0 || slot == 0 || !std::ptr::with_exposed_provenance::<usize>(slot).is_aligned() {
        return Err("Fighter manager symbol missing or misaligned");
    }
    MANAGER_SLOT.store(slot, Ordering::Relaxed);
    MAPPING_OFFSET.store(offset, Ordering::Release);
    Ok(())
}

pub fn install() {
    #[cfg(feature = "diagnostic")]
    println!("[kirby_assist] DIAGNOSTIC: same-binary independent feature switches; all default off");
    #[cfg(not(feature = "diagnostic"))]
    println!("[kirby_assist] STANDARD: shared diagnostic startup; all system gates enabled");
    println!("[kirby_assist] DIAGNOSTIC hook: configuration begin");
    if let Err(error) = initialize_configuration() {
        println!("[kirby_assist] DIAGNOSTIC hook FAILED: {error}");
        return;
    }
    let Some(config) = CONFIG.get() else {
        return;
    };
    let (live, menu, master_switch, recording, attack_tracking) = startup_systems(config);
    let battle_requested = master_switch
        || (live && config.controls.enabled)
        || (recording && config.battle_log_enabled);
    if master_switch {
        // Until a native presence callback establishes scene ownership, an
        // unavailable resolver must not authorize activation inside a match.
        MASTER_IN_MATCH.store(true, Ordering::Release);
    }
    if battle_requested {
        println!("[kirby_assist] startup: battle native resolution begin");
        if let Err(error) = unsafe { resolve_battle_startup() } {
            println!("[kirby_assist] startup: battle assistance and recording unavailable ({error})");
        }
    }
    if MAPPING_OFFSET.load(Ordering::Acquire) == 0
        && !menu
        && !master_switch
        && !(cfg!(feature = "diagnostic") && attack_tracking)
    {
        println!("[kirby_assist] startup: no active systems");
        return;
    }
    println!("[kirby_assist] DIAGNOSTIC hook: registering common-load callback");
    match skyline::nro::add_hook(diagnose_passive_hook_on_nro) {
        Ok(()) => println!("[kirby_assist] DIAGNOSTIC hook: waiting for common; no hooks installed yet"),
        Err(error) => println!("[kirby_assist] DIAGNOSTIC hook FAILED: {error}"),
    }
}

fn diagnose_passive_hook_on_nro(info: &skyline::nro::NroInfo<'_>) {
    static INSTALLED: AtomicBool = AtomicBool::new(false);
    if info.name != "common" || INSTALLED.swap(true, Ordering::AcqRel) {
        return;
    }
    let Some(config) = CONFIG.get() else {
        return;
    };
    let (live, menu, master_switch, recording, attack_tracking) = startup_systems(config);
    let battle_ready = MAPPING_OFFSET.load(Ordering::Acquire) != 0;
    let live = live && battle_ready && config.controls.enabled;
    let recording = recording && battle_ready && config.battle_log_enabled;
    DIAGNOSTIC_LIVE_EXECUTION.store(live, Ordering::Release);
    #[cfg(not(test))]
    if live || recording {
        game::init_counter();
        game::scene::init();
        #[cfg(feature = "diagnostic")]
        game::init_collision_readers();
    }
    if battle_ready {
        println!("[kirby_assist] startup: common loaded; command hook installation begin");
        skyline::install_hook!(observe_commands);
        println!("[kirby_assist] startup: command hook installation returned");
        unsafe { install_mapper_if_ready(); }
    }
    let attack_tracking = attack_tracking && (live || cfg!(feature = "diagnostic"));
    if attack_tracking && !battle_ready {
        unsafe { install_attack_tracking(true); }
    }
    install_selected_systems(menu, master_switch, recording);
    println!("[kirby_assist] startup flags: assistance={live} menu={menu} master_switch={master_switch} recording={recording} attack_tracking={attack_tracking}");
}

// Standard uses the same runtime gate and deferred callback as Diagnostic.
// Configuration preferences still control the behavior of each installed system.
fn startup_systems(config: &Config) -> (bool, bool, bool, bool, bool) {
    #[cfg(feature = "diagnostic")]
    {
        (config.diagnostic_assistance_enabled, config.diagnostic_menu_enabled,
            config.diagnostic_master_switch_enabled, config.diagnostic_recording_enabled,
            config.diagnostic_attack_tracking_enabled)
    }
    #[cfg(not(feature = "diagnostic"))]
    {
        let _ = config;
        (true, true, true, true, true)
    }
}

fn install_selected_systems(menu: bool, master_switch: bool, recording: bool) {
    if recording {
        if let Some(config) = CONFIG.get() {
            println!("[kirby_assist] startup: recorder installation enabled={} max_mib={}", config.battle_log_enabled, config.battle_log_max_mib);
            game::configure_recording(config.battle_log_detail_stride, config.battle_log_stream_enabled);
            game::configure_collisions(config.diagnostic_collision_stride);
            game::install_recorder(config.battle_log_enabled, config.battle_log_max_mib);
        }
    }
    if menu {
        println!("[kirby_assist] startup: menu installation begin");
        settings_menu::install();
    }
    if master_switch {
        println!("[kirby_assist] startup: master switch installation begin");
        master_switch::install();
    }
}
