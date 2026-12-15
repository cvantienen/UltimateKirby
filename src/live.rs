//! Switch integration: observe fighter state on the game thread, publish button
//! requests, then overlay raw controller memory before mapping. No status writes.
//!
//! Separate callbacks, with an explicit gameplay/loading fence:
//! 1. The mapper records physical input for the selected local controller.
//! 2. A live fighter command callback validates identity/readiness, reads native
//!    observations and publishes copied input requests with a session ticket.
//! 3. The mapper binds the selected physical controller to its actual slot,
//!    refreshes a callback-discovered fighter, maps the overlay, then restores
//!    physical inputs. Discovery never enumerates fighters from the mapper.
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
#[path = "game_reader/live/defense/attack_sources.rs"]
mod attack_sources;
/// Loads and validates startup configuration before hook installation.
#[path = "live/session/config.rs"]
mod config;
/// Defines the native controller layout and mapper restoration helpers.
pub(crate) use crate::game_reader::controller;
/// Observes incoming melee/projectile contacts for configured counters.
#[path = "game_reader/live/defense/counter.rs"]
mod counter;
/// Builds cached blast-zone and trajectory observations during damage stop.
#[path = "game_reader/live/survival/damage.rs"]
mod damage;
/// Caches copied native facts for one synchronous observation.
#[path = "game_reader/live/game_reads/frame.rs"]
mod frame;
/// Converts copied native attack geometry for shared defense observations.
#[path = "game_reader/live/defense/hitboxes.rs"]
mod hitboxes;
/// Adapts Kirby observations to trip and forward-air follow-up policies.
#[path = "live/fighters/kirby_followups.rs"]
mod kirby_followups;
/// Contains pinned native parameter-table and key identifiers.
mod native_params {
    /// Native ground-braking parameter key.
    pub(super) const PARAM_GROUND_BRAKE: u64 = 0x0c8cc9db76;
    /// Native vertical air-acceleration parameter key.
    pub(super) const PARAM_AIR_ACCEL_Y: u64 = 0xba18057d9;
    /// Native stable vertical air-speed parameter key.
    pub(super) const PARAM_AIR_SPEED_Y_STABLE: u64 = 0x12ec5626fe;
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
#[path = "game_reader/live/observation.rs"]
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
#[path = "game_reader/live/game_reads/observations.rs"]
pub(crate) mod observations;
/// Adapts copied attack geometry to the core projectile-reflection policy.
#[path = "game_reader/live/defense/reflect.rs"]
mod reflect;
/// Owns runtime gates and local-session teardown.
#[path = "live/session/runtime.rs"]
mod runtime;
/// Manages in-game settings state and saved menu interactions.
pub(crate) mod settings_menu;
/// Stores callback-shared session and policy state.
#[path = "live/session/state.rs"]
mod state;
/// Reads native passive-transition eligibility for frame-by-frame auto-tech.
#[path = "game_reader/live/survival/tech.rs"]
mod tech;
/// Coordinates Training Modpack input handoff and passthrough state.
#[path = "live/session/training.rs"]
mod training;

use config::load_config;
use controller::{selected_controller, trace, ControllerRestore, MappedInputs};
use kirby_assist_core::shared::controller::action_owner::ActionOwnership;
use kirby_assist_core::shared::controller::action_owner::Intent;
use kirby_assist_core::shared::controller::action_owner::Owner;
use kirby_assist_core::runtime::training_test;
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
    ManualContext, ManualOverlay, TurboOutput, TurboState, TURBO_TRIGGER,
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
/// Explicit saves replace compact definitions without publishing static menus.
/// Marks the sequence library as changed by an explicit save.
static SEQUENCES_UPDATED: AtomicBool = AtomicBool::new(false);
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
const REQUEST_LIFETIME: Duration = Duration::from_millis(35);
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
    {
        if passive_execution() && !game::queries::recording_enabled() {
            static FIRST_CALL: AtomicBool = AtomicBool::new(false);
            let first = !FIRST_CALL.swap(true, Ordering::Relaxed);
            if first {
                println!("[kirby_assist] DIAGNOSTIC mapper: first invocation; calling original");
            }
            let restore = CONFIG.get().filter(|config| startup_systems(config).1)
                .and_then(|_| mapper::prepare_standalone_menu(wrapper, index));
            original!()(mappings, index, output, wrapper, arg);
            if let Some(saved) = restore { mapper::restore_passthrough(saved, index); }
            if first {
                println!("[kirby_assist] DIAGNOSTIC mapper: first original call completed");
            }
            return;
        }
    }
    {
        let sample = game::sample_mapper(wrapper, index);
        // Copy physical input only after establishing a current battle/fighter route,
        // but before the mapper or assistance can overlay the controller packet.
        let physical = if game::queries::recording_enabled()
            && sample.as_ref().is_some_and(|sample| game::coordinator_capture_current(sample, index)) {
            CONFIG.get().and_then(|config| controller::selected_controller(wrapper, index, config.player_index))
                .filter(|controller| controller::connected(*controller) != 0)
                .map(|controller| (Instant::now(), game::recording::ControllerState {
                    buttons: trace(controller).held as u64,
                    sticks: [(*controller).left_stick_x, (*controller).left_stick_y,
                        (*controller).right_stick_x, (*controller).right_stick_y],
                    triggers: [(*controller).left_trigger, (*controller).right_trigger],
                }))
        } else { None };
        let fence = game::packet_fence().filter(|(_, _, captured)| captured.elapsed() < CONTROLLER_SAMPLE_LIFETIME)
            .filter(|_| observations::battle_menu_ready_go() == Some(true))
            .map(|(generation, revision, _)| (generation, revision));
        let _sample_lease = game::SampleLease::install(sample);
        let _capture_lease = game::queries::CaptureLease::acquire();
        let _recording_lease = mapper::RecordingLease { sample, index, output, physical, fence };
        let poll = mapper::prepare_poll(wrapper, index, output, sample.is_some());
        original!()(mappings, index, output, wrapper, arg);
        poll.finish(output, index);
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
    observe_master_presence(object);
    if first_fighter {
        println!("[kirby_assist] boot: presence observation returned");
    }
    install_mapper_if_ready();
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
    if first {
        println!("[kirby_assist] boot: presence recording queries begin");
    }
    if game::queries::recording_enabled() {
        if observations::recording_result() == Some(true) {
            if let Some(result) = observations::recording_match_result() {
                game::recording_result(result);
            }
            game::recording_ended();
        }
        if let Some(active) = observations::recording_active() {
            game::recording_phase(active);
        }
    }
    if first {
        println!("[kirby_assist] boot: presence recording queries returned; scene queries begin");
    }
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
        if CONFIG.get().is_some_and(|config| startup_systems(config).4)
            && (!passive_execution() || cfg!(feature = "diagnostic"))
        {
            install_attack_tracking();
        }
    }
}
unsafe fn install_attack_tracking() {
    static INSTALLED: AtomicBool = AtomicBool::new(false);
    if !INSTALLED.swap(true, Ordering::AcqRel) {
        attack_sources::install();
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
    let battle_requested = (live && config.controls.enabled) || (recording && config.battle_log_enabled);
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
    if battle_ready {
        println!("[kirby_assist] startup: common loaded; command hook installation begin");
        skyline::install_hook!(observe_commands);
        println!("[kirby_assist] startup: command hook installation returned");
    }
    let attack_tracking = attack_tracking && (live || cfg!(feature = "diagnostic"));
    if attack_tracking && !battle_ready {
        unsafe { install_attack_tracking(); }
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
