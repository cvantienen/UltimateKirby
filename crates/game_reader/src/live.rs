//! Sole owner of game-state hooks, native sampling and TCP. Consumers subscribe at common-module load.
use crate::game_reader as game;
pub(crate) use game::controller;
use game_reader_api::{self as api, codec as bridge, input::mapper_offset};
mod facts;
use skyline::hooks::{getRegionAddress, Region};
use std::{
    ffi::c_void,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        OnceLock,
    },
};
/// Tracks bounded copied IDs for attacks that may be projectiles.
#[path = "game_reader/adapters/attack_sources.rs"]
mod attack_sources;
/// Contains pinned native parameter-table and key identifiers.
pub(crate) use api::facts::native_params;
/// Implements bounded read-only native queries for fighters and stage geometry.
#[path = "game_reader/reads/mod.rs"]
pub(crate) mod observations;
static MANAGER_SLOT: AtomicUsize = AtomicUsize::new(0);
static MAPPING_OFFSET: AtomicUsize = AtomicUsize::new(0);
static MAPPING_CALLBACK: AtomicBool = AtomicBool::new(false);
static COMMAND_CALLBACK: AtomicBool = AtomicBool::new(false);
pub(crate) static PLAYER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
// This flag belongs to the exclusive mapper, never to TCP or passive consumers.
static ENABLED: AtomicBool = AtomicBool::new(true);
static INTRO: AtomicBool = AtomicBool::new(false);
static SUBSCRIBER: OnceLock<api::Mapper> = OnceLock::new();
static OBSERVERS: [OnceLock<api::Observer>; 8] = [const { OnceLock::new() }; 8];

/// Register a passive, process-lifetime consumer independently of TCP and the mapper.
/// # Safety
/// The callback must remain loaded and must not retain pointers or block.
#[no_mangle]
pub unsafe extern "C" fn game_reader_observe_v7(version: u32, callback: api::Observer) -> bool {
    version == api::VERSION && REGISTERED.load(Ordering::Acquire)
        && OBSERVERS.iter().any(|slot| slot.set(callback).is_ok())
}
fn subscriber_active() -> bool {
    ENABLED.load(Ordering::Acquire) && SUBSCRIBER.get().is_some()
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
        api::FACT if subscriber_active() && MAPPING_CALLBACK.load(Ordering::Acquire) => {
            return bridge::decode(input)
                .and_then(|request| facts::read(request, output))
                .unwrap_or(0);
        }
        api::input::REPORT_ASSISTED => {
            let Some(input) = bridge::decode(input) else { return 0 };
            if !game::controller_capture::report_assisted(input) { return 0; }
        }
        api::STATUS => {
            let t = game::transport::status();
            return bridge::encode(
                &api::Status {
                    reader: ENABLED.load(Ordering::Acquire),
                    body: game::hurtboxes::verified(),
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
                        attack_sources::clear();
                        INTRO.store(false, Ordering::Release);
                    }
                }
                api::TCP => game::transport::set_enabled(on),
                _ => {
                    if on && subscriber_active() {
                        attack_sources::tracking(true)
                    } else {
                        attack_sources::clear()
                    }
                }
            }
        }
        api::CONTROLLERS => {
            let pads: [Option<u64>; 8] =
                std::array::from_fn(|i| game::hid::selected_hid_buttons(i as u32));
            return bridge::encode(&pads, output).unwrap_or(0);
        }
        api::SELECT_PLAYER | api::HID => {
            let Some(player) = bridge::decode::<u32>(input).filter(|p| *p < 8) else {
                return 0;
            };
            let buttons = game::hid::selected_hid_buttons(player);
            if op == api::HID {
                return bridge::encode(&buttons, output).unwrap_or(0);
            }
            if buttons.is_none() {
                return 0;
            }
            PLAYER.store(player, Ordering::Release);
        }
        _ => return 0,
    }
    bridge::encode(&(), output).unwrap_or(0)
}

fn baseline(index: i32, sample: Option<&game::sampling::MatchSample>, consume_intro: bool) -> api::Baseline {
    let mut b = api::Baseline {
        index,
        stage: -1,
        ready: -1,
        changing: -1,
        ..Default::default()
    };
    if consume_intro && !ENABLED.load(Ordering::Acquire) {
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
    b.intro = u8::from(if consume_intro { INTRO.swap(false, Ordering::AcqRel) } else { INTRO.load(Ordering::Acquire) });
    if let Some(s) = sample {
        if let Some(f) = s
            .fighter(s.local, std::time::Instant::now())
            .filter(|f| f.has_combat_state())
        {
            b.stage = s.stage_id.unwrap_or(-1);
            b.verified_layout = game::verified_layout().into();
            b.unresolved = s.context.unresolved_entries;
            b.roster = s.roster_ids.map(|id| id.unwrap_or(u32::MAX));
            for (out, actor) in b.actors.iter_mut().zip(&s.fighters) {
                let Some(actor) = actor else { continue };
                out.present = 1;
                out.id = actor.id;
                out.kind = actor.kind;
                out.status = actor.status;
                out.situation = actor.situation;
                out.entry = actor.additional.entry_id.unwrap_or(-1);
                if actor.stable_combat_pose() {
                    out.pose_valid = 1;
                    out.team = actor.team;
                    out.previous_status = actor.previous_status;
                    out.stopped = actor.stopped.into();
                    out.links = actor.capture_links.map(u8::from);
                    out.scale = actor.additional.scale.unwrap_or(f32::NAN);
                    out.motion_end = actor.additional.motion_end.unwrap_or(f32::NAN);
                    out.shield = actor
                        .additional
                        .shield
                        .map_or([f32::NAN; 2], |v| [v.current, v.maximum]);
                    out.motion = actor.motion;
                    out.frame = actor.frame;
                    out.rate = actor.rate;
                    out.position = actor.position;
                    out.velocity = actor.velocity;
                    out.facing = actor.facing;
                    out.damage = actor.damage;
                }
            }
            b.sampled = 1;
            b.generation = s.generation;
            b.update = s.update;
            b.local = f.id;
            b.scale = f.additional.scale.unwrap_or(f32::NAN);
            b.motion = f.motion;
            b.capture_link = f.capture_links.contains(&true).into();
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

unsafe fn notify_observers(reader: &mut game::Reader, wrapper: *mut c_void, index: i32) {
    thread_local! {
        static SCENE: std::cell::Cell<Option<(i32, bool)>> = const { std::cell::Cell::new(None) };
        static GENERATION: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    }
    if matches!(observations::battle_phase(), Some(observations::BattlePhase::Idle | observations::BattlePhase::Results)) {
        SCENE.set(None);
        return;
    }
    let Some(tick) = reader.tick else { return };
    let Some(pad) = controller::local_controller(wrapper, index) else { return };
    if controller::connected(pad) == 0 { return; }
    let Some(sample) = reader.read(Some(index)) else { return };
    let mut base = baseline(index, Some(&sample), false);
    if base.sampled == 0 || !game::verified_tick(tick) || !observations::valid_local_route(base.local, index) {
        return;
    }
    let scene = Some((base.stage, sample.context.training));
    if SCENE.replace(scene) != scene {
        GENERATION.set(GENERATION.get().wrapping_add(1));
    }
    base.generation = GENERATION.get();
    base.update = tick.into();
    let physical = (*pad).report();
    for observer in OBSERVERS.iter().filter_map(OnceLock::get) {
        observer(tick, &base, &physical);
    }
}

// This stack context never leaves the synchronous controller callback.
struct Mapping {
    call: Option<unsafe extern "C" fn(*mut c_void, i32, *mut c_void, *mut c_void, bool)>,
    mappings: *mut c_void,
    index: i32,
    output: *mut c_void,
    wrapper: *mut c_void,
    arg: bool,
    mapped: *mut api::MappedInputs,
}
unsafe extern "C" fn invoke(ctx: *mut c_void) {
    let m = &mut *ctx.cast::<Mapping>();
    if let Some(call) = m.call.take() {
        call(m.mappings, m.index, m.output, m.wrapper, m.arg);
        if !m.mapped.is_null() {
            let mapped = controller::mapped_inputs(m.output);
            *m.mapped = api::MappedInputs {
                buttons: mapped.buttons,
                left_x: mapped.left_x,
                left_y: mapped.left_y,
                right_x: mapped.right_x,
                right_y: mapped.right_y,
            };
        }
    }
}
#[skyline::hook(offset = MAPPING_OFFSET.load(Ordering::Relaxed))]
/// Observe physical input before dispatch and copy the native result afterward.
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
    let recording = game::recording_enabled();
    let observing = OBSERVERS[0].get().is_some();
    let mut reader = (recording || observing || enabled && SUBSCRIBER.get().is_some()).then(game::Reader::new);
    if recording {
        if let Some(r) = reader.as_mut() {
            game::recording_pulse(true, r);
        }
    }
    let _capture = recording.then(|| game::controller_capture::begin(wrapper, index, output));
    if observing {
        if let Some(reader) = reader.as_mut() {
            notify_observers(reader, wrapper, index);
        }
    }
    if let Some(callback) = SUBSCRIBER.get() {
        let sample = reader
            .as_mut()
            .filter(|_| enabled)
            .and_then(|r| game::sample_mapper(wrapper, index, r));
        let base = baseline(index, sample.as_ref(), true);
        let _lease = game::SampleLease::install(sample);
        let pad = controller::local_controller(wrapper, index).unwrap_or(std::ptr::null_mut());
        let physical = pad
            .as_ref()
            .map(controller::Controller::report)
            .unwrap_or_default();
        let mut proposed = physical;
        let mut result = api::MappedInputs::default();
        let mapped = if !output.is_null() && output.cast::<controller::MappedInputs>().is_aligned()
        {
            std::ptr::addr_of_mut!(result)
        } else {
            std::ptr::null_mut()
        };
        let report = if pad.is_null() {
            std::ptr::null_mut()
        } else {
            std::ptr::addr_of_mut!(proposed)
        };
        let mut mapping = Mapping {
            mapped,
            call: Some(original!()),
            mappings,
            index,
            output,
            wrapper,
            arg,
        };
        let ctx = std::ptr::addr_of_mut!(mapping).cast();
        callback(index, report.cast(), mapped.cast(), &base, invoke, ctx, pad.cast());
        invoke(ctx);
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
    if callback_guard.is_none()
        || (!game::recording_enabled() && !subscriber_active())
        || MAPPING_CALLBACK.load(Ordering::Acquire)
        || category != 0
        || !game::object_pointer_aligned(object)
    {
        return flags;
    }
    let id = game::battle_object_id(object);
    if id >> 28 != api::objects::OBJECT_CATEGORY_FIGHTER
        || !game::is_active(id)
        || game::module_accessor(id) != object
    {
        return flags;
    }
    if game::recording_enabled() {
        game::recording_pulse(false, &mut game::Reader::new());
    }
    if subscriber_active() && game::scene_status(object) == api::fighters::native_states::status::ENTRY {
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

static REGISTERED: AtomicBool = AtomicBool::new(false);

/// Register one process-lifetime consumer. No consumer is required for TCP capture.
/// # Safety
/// The callback must remain valid until title exit and match the negotiated ABI.
#[no_mangle]
pub unsafe extern "C" fn game_reader_subscribe_v7(
    version: u32,
    callback: api::Mapper,
) -> Option<api::Exchange> {
    if version != api::VERSION || !REGISTERED.load(Ordering::Acquire) {
        return None;
    }
    SUBSCRIBER.set(callback).ok()?;
    Some(exchange)
}

pub fn install() {
    if let Err(e) = unsafe { resolve_battle_startup() } {
        println!("[game_reader] unavailable: {e}");
        return;
    }
    if let Err(e) = skyline::nro::add_hook(common) {
        println!("[game_reader] registration failed: {e}");
        return;
    }
    REGISTERED.store(true, Ordering::Release);
}
fn common(info: &skyline::nro::NroInfo<'_>) {
    static ONCE: AtomicBool = AtomicBool::new(false);
    game::scene::module_loaded(&info.name);
    if info.name != "common" || ONCE.swap(true, Ordering::AcqRel) {
        return;
    }
    game::init_counter();
    game::scene::init();
    game::init_collision_readers();
    game::transport::set_enabled(crate::config::tcp_enabled());
    unsafe {
        attack_sources::install();
    }
    skyline::install_hooks!(observe_commands, map_controls);
    println!(
        "[game_reader] native ready, tcp={}",
        game::transport::status().enabled
    );
}
