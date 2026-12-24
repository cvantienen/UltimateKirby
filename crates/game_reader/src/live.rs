//! Sole owner of game-state hooks, native sampling and TCP. Assistance is optional.
use crate::game_reader as game;
pub(crate) use game::controller;
use kirby_assist_core::{
    assistance::{ledge_trump::nearest_floor_edge, survival::combat_assist::SdiContext},
    bridge,
    live_input::{mapper_hook::mapper_offset, LiveConfig as Config},
    manual_controls::ManualContext,
    shared::observations::gameplay::GameplayContext,
};
use skyline::hooks::{getRegionAddress, Region};
use std::{
    ffi::c_void,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        OnceLock,
    },
};
use kirby_assist_core::bridge::api;
/// Tracks bounded copied IDs for attacks that may be projectiles.
#[path = "game_reader/adapters/attack_sources.rs"]
mod attack_sources;
use kirby_assist_core::bridge::tech_types;
/// Builds cached blast-zone and trajectory observations during damage stop.
#[path = "game_reader/adapters/damage.rs"]
mod damage;
/// Caches copied native facts for one synchronous observation.
#[path = "game_reader/reads/frame.rs"]
mod frame;
/// Converts copied native attack geometry for shared defense observations.
#[path = "game_reader/adapters/hitboxes.rs"]
mod hitboxes;
use kirby_assist_core::fighters::kirby as kirby_followups;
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
/// Implements bounded read-only native queries for fighters and stage geometry.
#[path = "game_reader/reads/mod.rs"]
pub(crate) mod observations;
/// Reads native passive-transition eligibility for frame-by-frame auto-tech.
#[path = "game_reader/adapters/tech.rs"]
mod tech;
use observations::{combat_targets, nearest_ledge_opponent};
use tech::assess_tech;
#[path = "game_reader/acquisition/mod.rs"]
mod observation;
static MANAGER_SLOT: AtomicUsize = AtomicUsize::new(0);
static MAPPING_OFFSET: AtomicUsize = AtomicUsize::new(0);
static MAPPING_CALLBACK: AtomicBool = AtomicBool::new(false);
static COMMAND_CALLBACK: AtomicBool = AtomicBool::new(false);
pub(crate) static PLAYER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static ENABLED: AtomicBool = AtomicBool::new(true);
static INTRO: AtomicBool = AtomicBool::new(false);
static ASSIST: OnceLock<api::Mapper> = OnceLock::new();
fn feature_activity_allowed() -> bool {
    ENABLED.load(Ordering::Acquire) && ASSIST.get().is_some()
}

unsafe extern "C" fn exchange(
    op: u32,
    input: *const u8,
    len: usize,
    output: *mut u8,
    cap: usize,
) -> usize {
    if input.is_null() || output.is_null() || len > bridge::MAX_BYTES || cap > bridge::MAX_BYTES {
        return 0;
    }
    let input = std::slice::from_raw_parts(input, len);
    let output = std::slice::from_raw_parts_mut(output, cap);
    match op {
        api::COLLECT if feature_activity_allowed() && MAPPING_CALLBACK.load(Ordering::Acquire) => {
            return bridge::decode(input)
                .and_then(|request| observation::collect(request))
                .and_then(|response| bridge::encode(&response, output))
                .unwrap_or(0);
        }
        api::STATUS => {
            let t = game::transport::status();
            return bridge::encode(
                &api::Status {
                    reader: ENABLED.load(Ordering::Acquire),
                    body: game::hurtboxes::verified(),
                    reflect: false,
                    enabled: t.enabled,
                    connected: t.connected,
                    error: t.error,
                    frames: t.frames,
                    dropped: t.dropped,
                    read_failures: t.read_failures,
                    queued: t.queued,
                    bytes: t.bytes,
                    fps: t.fps,
                    bytes_per_sec: t.bytes_per_sec,
                },
                output,
            )
            .unwrap_or(0);
        }
        api::READER | api::TCP | api::TRACK => {
            let Some(on) = bridge::decode::<bool>(input) else {
                return 0;
            };
            match op {
                api::READER => {
                    ENABLED.store(on, Ordering::Release);
                    if !on {
                        game::transport::set_enabled(false);
                        attack_sources::clear();
                        INTRO.store(false, Ordering::Release);
                    }
                }
                api::TCP => game::transport::set_enabled(on && ENABLED.load(Ordering::Acquire)),
                _ => {
                    if on && feature_activity_allowed() {
                        attack_sources::tracking(true)
                    } else {
                        attack_sources::clear()
                    }
                }
            }
        }
        api::CONTROLLERS => {
            let pads: [Option<u64>; 8] = std::array::from_fn(|i| game::hid::selected_hid_buttons(i as u32));
            return bridge::encode(&pads, output).unwrap_or(0);
        }
        api::SELECT_PLAYER => {
            let Some(player) = bridge::decode::<u32>(input).filter(|p| *p < 8) else { return 0 };
            if game::hid::selected_hid_buttons(player).is_none() { return 0; }
            PLAYER.store(player, Ordering::Release);
        }
        api::HID => {
            let Some(player)=bridge::decode::<u32>(input).filter(|p|*p<8) else{return 0};
            return bridge::encode(&game::hid::selected_hid_buttons(player),output).unwrap_or(0);
        }
        api::OVERLAY => {
            let Some(state)=bridge::decode::<(bool,u8,i32)>(input) else{return 0};
            game::screens::overlay(state);
        }
        _ => return 0,
    }
    bridge::encode(&(), output).unwrap_or(0)
}

fn baseline(index: i32, sample: Option<&game::sampling::MatchSample>) -> api::Baseline {
    let mut b = api::Baseline {
        index,
        ready: -1,
        changing: -1,
        ..Default::default()
    };
    if !ENABLED.load(Ordering::Acquire) {
        return b;
    }
    unsafe {
        b.ready = observations::battle_menu_ready_go()
            .or_else(|| {
                observations::battle_phase().map(|p| p == observations::BattlePhase::Playing)
            })
            .map_or(-1, i8::from);
        b.training = u8::from(game::is_training_mode());
    }
    b.intro = u8::from(INTRO.swap(false, Ordering::AcqRel));
    if let Some(s) = sample {
        if let Some(f) = s
            .fighter(s.local, std::time::Instant::now())
            .filter(|f| f.has_combat_state())
        {
            b.sampled = 1;
            b.generation = s.generation;
            b.update = s.update;
            b.local = f.id;
            b.status = f.status;
            b.kind = f.kind;
            b.age_us = s.captured.elapsed().as_micros() as u64;
            b.situation = f.situation;
            b.stopped = f.stopped.into();
            b.captured = (f.capture || f.capture_links.contains(&true)).into();
            b.changing = f.additional.readiness.status_changing.map_or(-1, i8::from);
            b.has_next = f.additional.readiness.next_status.is_some().into();
            b.next_status = f.additional.readiness.next_status.unwrap_or_default();
        }
    }
    b
}

// This stack context never leaves the synchronous controller callback.
struct Mapping {
    call: Option<unsafe extern "C" fn(*mut c_void, i32, *mut c_void, *mut c_void, bool)>,
    mappings: *mut c_void,
    index: i32,
    output: *mut c_void,
    wrapper: *mut c_void,
    arg: bool,
    pad:*mut controller::Controller,
    physical:api::Report,
    proposed:*const api::Report,
    mapped:*mut api::MappedInputs,
}
unsafe extern "C" fn invoke(ctx: *mut c_void) {
    let m = &mut *ctx.cast::<Mapping>();
    if let Some(call) = m.call.take() {
        // Restoring an unchanged report would undo the native mapper's own updates.
        let overlay = !m.pad.is_null() && controller::overlay_changed(&m.physical, &*m.proposed);
        if overlay {
            (*m.pad).apply_report(*m.proposed);
        }
        call(m.mappings, m.index, m.output, m.wrapper, m.arg);
        if overlay {
            (*m.pad).apply_report(m.physical);
        }
        if !m.mapped.is_null(){
            let mapped=controller::mapped_inputs(m.output);
            *m.mapped=api::MappedInputs{buttons:mapped.buttons,left_x:mapped.left_x,left_y:mapped.left_y,right_x:mapped.right_x,right_y:mapped.right_y};
        }
    }
}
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
    let enabled = ENABLED.load(Ordering::Acquire);
    let recording = enabled && game::recording_enabled();
    if recording {
        use observations::BattlePhase;
        let phase=match observations::battle_phase(){Some(BattlePhase::Playing)=>2,Some(BattlePhase::Idle)=>1,Some(BattlePhase::Results)=>3,None=>0};
        game::screens::observe(phase,game::is_training_mode());
    }
    let mut reader = enabled.then(game::Reader::new);
    if recording {
        if let Some(r) = reader.as_mut() {
            game::recording_pulse(true, r);
        }
    }
    let capture = recording.then(|| game::controller_capture::begin(wrapper, index, output));
    if let Some(assist) = ASSIST.get() {
        let sample = reader
            .as_mut()
            .and_then(|r| game::sample_mapper(wrapper, index, r));
        let base = baseline(index, sample.as_ref());
        let _lease = game::SampleLease::install(sample);
        let mut decision = api::Decision::default();
        let pad=controller::local_controller(wrapper,index).unwrap_or(std::ptr::null_mut());
        let physical=pad.as_ref().map(controller::Controller::report).unwrap_or_default();
        let mut proposed=physical;
        let mut result=api::MappedInputs::default();
        let mapped=if !output.is_null() && output.cast::<controller::MappedInputs>().is_aligned(){std::ptr::addr_of_mut!(result)}else{std::ptr::null_mut()};
        let report=if pad.is_null(){std::ptr::null_mut()}else{std::ptr::addr_of_mut!(proposed)};
        let mut mapping = Mapping {
            pad,physical,proposed:report,mapped,
            call: Some(original!()),
            mappings,
            index,
            output,
            wrapper,
            arg,
        };
        let ctx = std::ptr::addr_of_mut!(mapping).cast();
        assist(index, report.cast(), mapped.cast(), &base, &mut decision, invoke, ctx);
        invoke(ctx);
        if let Some(c) = capture.filter(|_| decision.valid == 1) {
            c.decision(sample.map(|s| s.local), decision.flags, decision.owner);
        }
    } else {
        original!()(mappings, index, output, wrapper, arg);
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
    let callback_guard = controller::CallbackGuard::acquire(&COMMAND_CALLBACK);
    let flags = original!()(object, category);
    if !ENABLED.load(Ordering::Acquire)
        || callback_guard.is_none()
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
    if game::recording_enabled() {
        game::recording_pulse(false, &mut game::Reader::new());
    }
    if game::scene_status(object) == kirby_assist_core::fighters::native_states::status::ENTRY {
        INTRO.store(true, Ordering::Release);
    }
    flags
}
use game::game_command_flags;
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
    if let Err(e) = unsafe { resolve_battle_startup() } {
        println!("[game_reader] unavailable: {e}");
        return;
    }
    if let Err(e) = skyline::nro::add_hook(common) {
        println!("[game_reader] registration failed: {e}");
    }
}
fn common(info: &skyline::nro::NroInfo<'_>) {
    static ONCE: AtomicBool = AtomicBool::new(false);
    if info.name != "common" || ONCE.swap(true, Ordering::AcqRel) {
        return;
    }
    game::init_counter();
    game::scene::init();
    game::init_collision_readers();
    let mut ptr = 0usize;
    unsafe {
        if skyline::nn::ro::LookupSymbol(&mut ptr, c"kirby_assist_attach_v2".as_ptr().cast()) == 0
            && ptr != 0
            && ptr % 4 == 0
        {
            let attach: api::Attach = std::mem::transmute(ptr);
            let mut provider=None;
            if let Some(callback) = attach(api::VERSION, exchange, &mut provider) {
                if provider.is_some_and(kirby_assist_core::fighters::fighter_data::install_provider) {
                    let _ = ASSIST.set(callback);
                }
            }
        }
        attack_sources::install(ASSIST.get().is_some());
    }
    skyline::install_hooks!(observe_commands, map_controls);
    println!(
        "[game_reader] native ready, assist={} tcp=off",
        ASSIST.get().is_some()
    );
}
