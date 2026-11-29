//! Read-only observation using public ultimate-research/skyline-smash declarations.
//! Verified source revision: d2ca90d9ecffdf9bf58efe6bcf4dd49f62ea1435, src/cpp.rs.
//! Native reads stay in callbacks; no menu-memory guesses or gameplay writes.
use crate::observation::{
    FighterObservation, GameContextObservation, TimedFighterObservation, FIGHTER_OBSERVATIONS,
    GAME_CONTEXT_OBSERVATION, OBSERVATION_INTERVAL,
};
use std::{
    ffi::c_void,
    sync::atomic::{AtomicU64, AtomicUsize, Ordering},
    time::Instant,
};

type NativeObject = c_void;
/// Retains only the exported singleton slot; fighter accessors are borrowed within callbacks.
static FIGHTER_MANAGER_SLOT: AtomicUsize = AtomicUsize::new(0);
/// Continues across scene changes so delayed packets cannot masquerade as new samples.
static NEXT_SAMPLE_SEQUENCE_NUMBER: AtomicU64 = AtomicU64::new(1);

extern "C" {
    #[link_name = "\u{1}_ZN3app8lua_bind40ControlModule__get_command_flag_cat_implEPNS_26BattleObjectModuleAccessorEi"]
    fn native_command_flags(object: *mut NativeObject, category: i32) -> i32;
    #[link_name = "\u{1}_ZN3app8lua_bind32FighterManager__entry_count_implEPNS_14FighterManagerE"]
    fn native_entry_count(manager: *mut NativeObject) -> i32;
    #[link_name = "\u{1}_ZN3app8lua_bind33FighterManager__get_entry_id_implEPNS_14FighterManagerEi"]
    fn native_entry_identifier(manager: *mut NativeObject, ordinal: i32) -> i32;
    #[link_name = "\u{1}_ZN3app8lua_bind38FighterManager__get_fighter_entry_implEPNS_14FighterManagerENS_14FighterEntryIDE"]
    fn native_fighter_entry(manager: *mut NativeObject, entry: i32) -> u64;
    #[link_name = "\u{1}_ZN3app8lua_bind37FighterEntry__current_fighter_id_implEPNS_12FighterEntryE"]
    fn native_current_fighter_identifier(entry: *mut NativeObject) -> u64;
    #[link_name = "\u{1}_ZN3app8lua_bind35FighterManager__is_result_mode_implEPNS_14FighterManagerE"]
    fn native_result_mode(manager: *mut NativeObject) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind32FighterManager__is_ready_go_implEPNS_14FighterManagerE"]
    fn native_ready_go(manager: *mut NativeObject) -> bool;
    #[link_name = "\u{1}_ZN3app16sv_battle_object9is_activeEj"]
    fn native_object_active(identifier: u32) -> bool;
    #[link_name = "\u{1}_ZN3app16sv_battle_object15module_accessorEj"]
    fn native_module_accessor(identifier: u32) -> *mut NativeObject;
    #[link_name = "\u{1}_ZN3app16sv_battle_object4kindEj"]
    fn native_fighter_kind(identifier: u32) -> i32;
    #[link_name = "\u{1}_ZN3app8lua_bind30StatusModule__status_kind_implEPNS_26BattleObjectModuleAccessorE"]
    fn native_status_kind(object: *mut NativeObject) -> i32;
    #[link_name = "\u{1}_ZN3app8lua_bind33StatusModule__situation_kind_implEPNS_26BattleObjectModuleAccessorE"]
    fn native_situation_kind(object: *mut NativeObject) -> i32;
    #[link_name = "\u{1}_ZN3app8lua_bind25PostureModule__pos_x_implEPNS_26BattleObjectModuleAccessorE"]
    fn native_position_x(object: *mut NativeObject) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind25PostureModule__pos_y_implEPNS_26BattleObjectModuleAccessorE"]
    fn native_position_y(object: *mut NativeObject) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind22PostureModule__lr_implEPNS_26BattleObjectModuleAccessorE"]
    fn native_facing_direction(object: *mut NativeObject) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind25DamageModule__damage_implEPNS_26BattleObjectModuleAccessorEi"]
    fn native_damage_percent(object: *mut NativeObject, slot: i32) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind24MotionModule__frame_implEPNS_26BattleObjectModuleAccessorE"]
    fn native_animation_frame(object: *mut NativeObject) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind30MotionModule__motion_kind_implEPNS_26BattleObjectModuleAccessorE"]
    fn native_motion_identifier(object: *mut NativeObject) -> u64;
    #[link_name = "\u{1}_ZN3app8lua_bind35KineticModule__get_sum_speed_x_implEPNS_26BattleObjectModuleAccessorEi"]
    fn native_velocity_x(object: *mut NativeObject, reserve: i32) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind35KineticModule__get_sum_speed_y_implEPNS_26BattleObjectModuleAccessorEi"]
    fn native_velocity_y(object: *mut NativeObject, reserve: i32) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind44FighterManager__get_fighter_information_implEPNS_14FighterManagerENS_14FighterEntryIDE"]
    fn native_fighter_information(manager: *mut NativeObject, entry: i32) -> *mut NativeObject;
    #[link_name = "\u{1}_ZN3app8lua_bind36FighterInformation__stock_count_implEPNS_18FighterInformationE"]
    fn native_stock_count(information: *mut NativeObject) -> u64;
    #[link_name = "\u{1}_ZN3app14sv_information8stage_idEv"]
    fn native_stage_identifier() -> i32;
}

/// Chains the game's original query unchanged and samples only current primary fighter entries.
/// # Safety
/// Skyline must supply a valid callback accessor and trampoline matching the pinned game ABI.
#[skyline::hook(replace = native_command_flags)]
unsafe fn observe_native_command_query(object: *mut NativeObject, category: i32) -> i32 {
    let command_flags = original!()(object, category);
    if category != 0 || object.is_null() {
        return command_flags;
    }
    let manager_slot = FIGHTER_MANAGER_SLOT.load(Ordering::Acquire);
    if manager_slot == 0 {
        return command_flags;
    }
    let manager = (manager_slot as *const *mut NativeObject).read();
    if manager.is_null() {
        return command_flags;
    }
    // Nonblocking acquisition also rejects reentrant native queries during sampling.
    let Ok(mut observations) = FIGHTER_OBSERVATIONS.try_lock() else {
        return command_flags;
    };
    let entry_count = native_entry_count(manager);
    if !(1..=8).contains(&entry_count) {
        observations.fill(None);
        return command_flags;
    }
    let ready_go = native_ready_go(manager);
    let result_mode = native_result_mode(manager);
    if let Ok(mut context) = GAME_CONTEXT_OBSERVATION.try_lock() {
        if context.map_or(true, |sample| {
            sample.sampled_instant.elapsed() >= OBSERVATION_INTERVAL
        }) {
            *context = Some(GameContextObservation {
                ready_go,
                result_mode,
                fighter_entry_count: entry_count as u32,
                stage_identifier: native_stage_identifier(),
                sampled_instant: Instant::now(),
            });
        }
    }
    if result_mode {
        observations.fill(None);
        return command_flags;
    }
    for ordinal in 0..entry_count {
        let entry_identifier = native_entry_identifier(manager, ordinal);
        if !(0..8).contains(&entry_identifier) {
            continue;
        }
        let entry = native_fighter_entry(manager, entry_identifier) as *mut NativeObject;
        if entry.is_null() {
            continue;
        }
        // Resolve IDs through exported manager APIs, never by reading an accessor byte offset.
        let Ok(object_identifier) = u32::try_from(native_current_fighter_identifier(entry)) else {
            continue;
        };
        if !native_object_active(object_identifier)
            || native_module_accessor(object_identifier) != object
        {
            continue;
        }
        let information = native_fighter_information(manager, entry_identifier);
        let remaining_stocks = if information.is_null() {
            None
        } else {
            u32::try_from(native_stock_count(information)).ok()
        };
        let sample_slot = &mut observations[entry_identifier as usize];
        let sampled_instant = Instant::now();
        if sample_slot.is_some_and(|sample| {
            sample.observation.fighter_object_identifier == object_identifier
                && sampled_instant.duration_since(sample.sampled_instant) < OBSERVATION_INTERVAL
        }) {
            break;
        }
        let observation = FighterObservation {
            player_entry_identifier: entry_identifier as u32,
            fighter_object_identifier: object_identifier,
            fighter_kind: native_fighter_kind(object_identifier),
            status_kind: native_status_kind(object),
            situation_kind: native_situation_kind(object),
            position_x: native_position_x(object),
            position_y: native_position_y(object),
            facing_direction: native_facing_direction(object),
            damage_percent: native_damage_percent(object, 0),
            animation_frame: native_animation_frame(object),
            motion_identifier: native_motion_identifier(object),
            remaining_stocks,
            // Public KINETIC_ENERGY_RESERVE_ATTRIBUTE_ALL is 0xFFFFFFFF (-1).
            velocity_x: native_velocity_x(object, -1),
            velocity_y: native_velocity_y(object, -1),
        };
        if observation.is_valid() {
            let sample_sequence_number = NEXT_SAMPLE_SEQUENCE_NUMBER
                .fetch_add(1, Ordering::Relaxed)
                .max(1);
            *sample_slot = Some(TimedFighterObservation {
                observation,
                sample_sequence_number,
                sampled_instant,
            });
        } else {
            *sample_slot = None;
        }
        break;
    }
    command_flags
}

/// Installs only the read-only observer, and only when the manager export is available.
/// Beginner explanation: missing native support leaves diagnostics working rather than guessing addresses.
pub fn install() {
    unsafe {
        let mut manager_slot = 0usize;
        skyline::nn::ro::LookupSymbol(
            &mut manager_slot,
            b"_ZN3lib9SingletonIN3app14FighterManagerEE9instance_E\0"
                .as_ptr()
                .cast(),
        );
        if manager_slot == 0 {
            return;
        }
        FIGHTER_MANAGER_SLOT.store(manager_slot, Ordering::Release);
        skyline::install_hook!(observe_native_command_query);
    }
}
