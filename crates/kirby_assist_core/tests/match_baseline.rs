//! Exercise the production coordinator, collector and reuse layer without Switch APIs.
#![allow(dead_code, unused_imports)]
thread_local! { static CAPTURE_ENABLED: std::cell::Cell<bool> = const { std::cell::Cell::new(true) }; }
thread_local! {
    static CAPTURED_GEOMETRY: RefCell<(Vec<game_reader::recording::GeometryObservation>, game_reader::recording::GeometryCoverage)> = RefCell::new((Vec::new(), Default::default()));
}
#[path = "support/stable_objects.rs"]
mod stable_objects;
use stable_objects::StableObjects;
use std::cell::{Cell, RefCell};
static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
use std::time::{Duration, Instant};

// True on the final ownership check, false on initial route discovery.
type RouteChange = (bool, fn());

thread_local! {
    static WORLD: RefCell<StableObjects<native::Object>> = const { RefCell::new(Vec::new()) };
    static CHANGE_ON_ROUTE_CHECK: Cell<Option<RouteChange>> = const { Cell::new(None) };
    static TICK: Cell<u32> = const { Cell::new(77) };
    static STAGE: Cell<i32> = const { Cell::new(7) };
    static LINKED: Cell<bool> = const { Cell::new(true) };
    static TRAINING: Cell<bool> = const { Cell::new(false) };
    static READY: Cell<bool> = const { Cell::new(true) };
    static READS: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    static REACTION_FRAMES: Cell<f32> = const { Cell::new(12.) };
    static INVALID_RESOURCES: Cell<bool> = const { Cell::new(false) };
    static POSITION_OVERRIDE: Cell<Option<[f32; 2]>> = const { Cell::new(None) };
    static OWNER_DRIFT: Cell<bool> = const { Cell::new(false) };
    static OWNER_READS: Cell<u32> = const { Cell::new(0) };
    static ATTACK_MODE: Cell<u8> = const { Cell::new(0) };
    static STATUS_CHANGE_ON_DAMAGE_READ: Cell<Option<(u32, i32)>> = const { Cell::new(None) };
    static SITUATION: Cell<i32> = const { Cell::new(0) };
    static ITEM: Cell<u64> = const { Cell::new(0) };
    static TRANSITIONING: Cell<bool> = const { Cell::new(false) };
    static NEXT_STATUS: Cell<i32> = const { Cell::new(18) };
}
mod native {
    pub unsafe fn status_changing(_: *mut Object) -> bool {
        READS.with(|r| r.borrow_mut().push("status_changing"));
        TRANSITIONING.with(Cell::get)
    }
    pub unsafe fn next_status_kind(_: *mut Object) -> i32 { NEXT_STATUS.get() }
    pub unsafe fn previous_situation_kind(_: *mut Object) -> i32 { 0 }
    pub unsafe fn motion_ended(_: *mut Object) -> bool { false }
    use super::*;
    pub const ALL_KINETIC_ENERGY_RESERVES: i32 = -1;
    pub const COLLISION_KIND_MASK_HIT: i32 = 2;
    pub unsafe fn game_entry_id(id: u32) -> i32 { id as i32 - 1 }
    pub unsafe fn ground_touch_position(_: *mut Object, _: u32) -> Vector2 {
        READS.with(|r| r.borrow_mut().push("ground_touch_position"));
        Vector2 { x: 1., y: 2. }
    }
    pub unsafe fn ground_touch_normal(_: *mut Object, _: u32) -> Vector2 {
        READS.with(|r| r.borrow_mut().push("ground_touch_normal"));
        Vector2 { x: 0., y: 1. }
    }
    pub unsafe fn ground_touch_material(_: *mut Object, _: u32) -> u64 {
        READS.with(|r| r.borrow_mut().push("ground_touch_material"));
        7
    }
    #[repr(C)]
    pub struct Vector2 {
        pub x: f32,
        pub y: f32,
    }
    #[repr(C)]
    pub struct Vector3 {
        pub x: f32,
        pub y: f32,
        pub z: f32,
    }
    #[derive(Clone, Copy)]
    pub struct Vector4 { pub x: f32, pub y: f32, pub z: f32, pub w: f32 }
    #[derive(Clone, Copy)]
    pub struct AttackGeometry {
        pub x: f32, pub y: f32, pub z: f32, pub x2: f32, pub y2: f32, pub z2: f32,
        pub size: f32, pub power: f32, pub slip: f32, pub hitlag: f32, pub sdi: f32,
        pub node: u64, pub angle: i32, pub kbg: i32, pub fkb: i32, pub bkb: i32,
        pub target_category: u16, pub situation: u16,
        pub target_lr: u16, pub target_part: u16, pub attribute: u64,
        pub sound_level: u8, pub sound_attribute: u8,
        pub reflectable: u8, pub absorbable: u8, pub properties_known: u8,
        pub no_scale: u8, pub shield: u8, pub catch_only: u8, pub shape: u32,
    }
    pub unsafe fn copy_attack_geometry_prefix(data: *const AttackGeometry) -> AttackGeometry {
        data.read()
    }
    pub unsafe fn kinetic_type(_: *mut Object) -> i32 {
        READS.with(|r| r.borrow_mut().push("kinetic_type"));
        3
    }
    pub unsafe fn attack_contact_mask(_: *mut Object) -> i32 { 0 }
    pub unsafe fn attack_status_contact_mask(_: *mut Object) -> i32 { 6 }
    pub unsafe fn is_training_mode() -> bool { TRAINING.get() }
    pub unsafe fn slow_rate() -> f32 {
        READS.with(|r| r.borrow_mut().push("slow_rate"));
        0.5
    }
    pub unsafe fn world_move_seed() -> u64 {
        READS.with(|r| r.borrow_mut().push("world_move_seed"));
        u64::MAX
    }
    pub unsafe fn grab_active(_: *mut Object, slot: i32) -> bool {
        READS.with(|r| r.borrow_mut().push("grab_active"));
        slot == 0
    }
    static ATTACK: AttackGeometry = AttackGeometry {
        x: 1., y: 2., z: 3., x2: 4., y2: 5., z2: 6., size: 2., power: 7.,
        slip: 0., hitlag: 1., sdi: 1., node: 9, angle: 45, kbg: 100, fkb: 0, bkb: 20,
        target_category: 0, situation: 3, target_lr: 1, target_part: 7,
        attribute: 0x123456789a, sound_level: 2, sound_attribute: 6,
        reflectable: 0, absorbable: 0, properties_known: 0, no_scale: 0, shield: 0, catch_only: 0, shape: 2,
    };
    pub unsafe fn attack_geometry(_: *mut Object, _: i32, _: bool) -> *const AttackGeometry {
        READS.with(|r| r.borrow_mut().push("attack_geometry"));
        match ATTACK_MODE.with(Cell::get) {
            0 => std::ptr::null(),
            2 => {
                let _nested = game_reader::reader::SampleLease::install(game_reader::reader::current());
                &ATTACK
            }
            3 => {
                WORLD.with(|w| w.borrow_mut()[0].active = false);
                &ATTACK
            }
            _ => &ATTACK,
        }
    }
    pub unsafe fn joint_position(
        _: *mut Object, _: u64, offset: *const Vector3, output: *mut Vector3, _: bool,
    ) {
        READS.with(|r| r.borrow_mut().push("joint_position"));
        let x = if ATTACK_MODE.with(Cell::get) == 4 { f32::NAN } else { (*offset).x };
        output.write(Vector3 { x, y: (*offset).y, z: (*offset).z });
    }
    pub unsafe fn cliff_position(_: *mut Object) -> Vector3 {
        READS.with(|r| r.borrow_mut().push("cliff_position"));
        Vector3 { x: 1.0, y: 2.0, z: 3.0 }
    }
    pub unsafe fn ray_check(
        _: *mut Object, origin: *const Vector2, displacement: *const Vector2, passable: bool,
    ) -> u64 {
        READS.with(|r| r.borrow_mut().push("ray_check"));
        ((*origin).x + (*origin).y + (*displacement).x + (*displacement).y) as u64
            + passable as u64
    }
    pub unsafe fn check_dead_area(point: *const Vector3) -> i32 {
        READS.with(|r| r.borrow_mut().push("check_dead_area"));
        ((*point).x + (*point).y + (*point).z) as i32
    }
    pub struct Object {
        pub id: u32,
        pub damage: f32,
        pub stopped: bool,
        pub active: bool,
        pub status: i32,
    }
    pub fn object_pointer_aligned(o: *const Object) -> bool {
        !o.is_null() && o.is_aligned()
    }
    pub unsafe fn battle_object_id(o: *mut Object) -> u32 {
        (*o).id
    }
    pub unsafe fn is_active(id: u32) -> bool {
        WORLD.with(|w| w.borrow().iter().any(|o| o.id == id && o.active))
    }
    pub unsafe fn module_accessor(id: u32) -> *mut Object {
        WORLD.with(|w| {
            w.borrow_mut()
                .iter_mut()
                .find(|o| o.id == id && o.active)
                .map(|o| &mut **o as *mut _)
                .unwrap_or(std::ptr::null_mut())
        })
    }
    macro_rules! scalar {
        ($name:ident, $ty:ty, $value:expr) => {
            pub unsafe fn $name(o: *mut Object) -> $ty {
                READS.with(|r| r.borrow_mut().push(stringify!($name)));
                ($value)(o)
            }
        };
    }
    scalar!(status_kind, i32, |o: *mut Object| (*o).status);
    scalar!(situation_kind, i32, |_| SITUATION.get());
    scalar!(motion_kind, u64, |_| 123);
    scalar!(motion_frame, f32, |_| 2.0);
    scalar!(motion_rate, f32, |_| 1.0);
    scalar!(facing, f32, |_| 1.0);
    scalar!(team, u64, |_| 0);
    scalar!(is_stop, bool, |o: *mut Object| (*o).stopped);
    scalar!(is_damage_stop, bool, |o: *mut Object| (*o).stopped);
    scalar!(pos_x, f32, |o: *mut Object| POSITION_OVERRIDE.with(|position| {
        position.get().map_or((*o).id as f32, |position| position[0])
    }));
    scalar!(pos_y, f32, |_| POSITION_OVERRIDE.with(|position| {
        position.get().map_or(0.0, |position| position[1])
    }));
    scalar!(hitstop_remaining, u64, |_| 3);
    scalar!(motion_end_frame, f32, |_| 30.0);
    scalar!(scale, f32, |_| 1.0);
    scalar!(pos_z, f32, |_| 0.0);
    scalar!(passable_ground, bool, |_| false);
    scalar!(cancel_enabled, bool, |_| true);
    pub unsafe fn team_owner_id(o: *mut Object) -> u64 {
        READS.with(|r| r.borrow_mut().push("team_owner_id"));
        let read = OWNER_READS.with(|n| { let value = n.get(); n.set(value + 1); value });
        u64::from((*o).id) + u64::from(OWNER_DRIFT.with(Cell::get) && read != 0)
    }

    macro_rules! auxiliary {
        ($name:ident, $ty:ty, $value:expr $(, $arg:ident: $arg_ty:ty)*) => {
            pub unsafe fn $name(_: *mut Object $(, $arg: $arg_ty)*) -> $ty {
                READS.with(|r| r.borrow_mut().push(stringify!($name)));
                $value
            }
        };
    }
    auxiliary!(reflected, bool, true);
    auxiliary!(reflection_count, u64, 2);
    auxiliary!(reflection_max, bool, false);
    auxiliary!(reflection_object_id, u64, 0);
    auxiliary!(reflection_team, u64, 0);
    auxiliary!(hit_team, u64, 0);
    auxiliary!(secondary_team, u64, 0);
    auxiliary!(secondary_hit_team, u64, 0);
    auxiliary!(sum_speed_vector, Vector3, Vector3 { x: 1., y: 2., z: reserve as f32 }, reserve: i32);
    auxiliary!(search_inflict, bool, false);
    auxiliary!(search_invalid_attack_mask, u64, 0);
    auxiliary!(search_situation, u64, 0);
    auxiliary!(ground_shape_kind, u64, 3);
    auxiliary!(ground_circle_radius, f32, 1.0);
    auxiliary!(ground_offset_x, f32, 1.0);
    auxiliary!(ground_offset_y, f32, 1.0);
    auxiliary!(ground_rhombus, *const Vector4, std::ptr::null(), _alternate: bool);
    auxiliary!(shield_is_turn, bool, group == 0, group: i32);
    auxiliary!(shield_is_front, bool, group == 0, group: i32);
    auxiliary!(shield_is_hop, bool, group == 0, group: i32);
    auxiliary!(shield_is_no_hop, bool, group == 0, group: i32);
    auxiliary!(shield_is_no_m_ball, bool, group == 0, group: i32);
    auxiliary!(shield_get_attack_limit, f32, 1.0 + group as f32, group: i32);
    auxiliary!(shield_get_attack_mul, f32, 1.0 + group as f32, group: i32);
    auxiliary!(shield_get_life_mul, f32, 1.0 + group as f32, group: i32);
    auxiliary!(shield_get_speed_mul, f32, 1.0 + group as f32, group: i32);
    auxiliary!(reflector_is_turn, bool, group == 0, group: i32);
    auxiliary!(reflector_is_front, bool, group == 0, group: i32);
    auxiliary!(reflector_is_hop, bool, group == 0, group: i32);
    auxiliary!(reflector_is_no_hop, bool, group == 0, group: i32);
    auxiliary!(reflector_is_no_m_ball, bool, group == 0, group: i32);
    auxiliary!(reflector_get_attack_limit, f32, 1.0 + group as f32, group: i32);
    auxiliary!(absorber_is_turn, bool, group == 0, group: i32);
    auxiliary!(absorber_is_front, bool, group == 0, group: i32);
    auxiliary!(absorber_is_hop, bool, group == 0, group: i32);
    auxiliary!(absorber_is_no_hop, bool, group == 0, group: i32);
    auxiliary!(absorber_is_no_m_ball, bool, group == 0, group: i32);
    auxiliary!(absorber_get_attack_limit, f32, 1.0 + group as f32, group: i32);
    auxiliary!(attack_slot_size, f32, slot as f32 + 2., slot: i32);
    auxiliary!(attack_slot_group, u64, slot as u64, slot: i32);
    auxiliary!(attack_reaction_effect, i32, slot + i32::from(alternate), slot: i32, alternate: bool);
    auxiliary!(attack_reaction_fix, i32, slot + i32::from(alternate), slot: i32, alternate: bool);
    auxiliary!(attack_reaction_add, i32, slot + i32::from(alternate), slot: i32, alternate: bool);
    auxiliary!(attack_shield_stiff_mul, f32, 1.0);
    auxiliary!(attack_power_mul_2nd, f32, 1.0);
    auxiliary!(attack_power_mul_3rd, f32, 1.0);
    auxiliary!(attack_power_mul_4th, f32, 1.0);
    auxiliary!(attack_power_mul_5th, f32, 1.0);
    auxiliary!(attack_reaction_mul_2nd, f32, 1.0);
    auxiliary!(attack_reaction_mul_3rd, f32, 1.0);
    auxiliary!(attack_reaction_mul_4th, f32, 1.0);
    auxiliary!(attack_get_power_up, f32, 1.0);
    auxiliary!(attack_get_power_up_attr, f32, 1.0);
    auxiliary!(attack_get_attack_power_mul_pattern, f32, 1.0);
    auxiliary!(attack_is_power_up_reaction, bool, false);
    auxiliary!(attack_is_constraint_pos, bool, false);
    auxiliary!(attack_indirect_team_no, u64, 0);
    auxiliary!(shield_team, i32, 0);
    auxiliary!(reflector_team, u64, 0);
    auxiliary!(absorber_team, u64, 0);
    auxiliary!(search_active, bool, part == 0, part: i32);
    auxiliary!(contact_latched, bool, mask == 4, mask: i32);
    auxiliary!(input_buttons, i32, 1);
    auxiliary!(input_previous_buttons, i32, -1);
    auxiliary!(input_triggers, i32, 1);
    auxiliary!(input_releases, i32, 1);
    auxiliary!(input_pad_flags, i32, 1);
    auxiliary!(previous_stick_x, f32, 0.75);
    auxiliary!(previous_stick_y, f32, 0.75);
    auxiliary!(sub_stick_x, f32, 0.75);
    auxiliary!(sub_stick_y, f32, 0.75);
    auxiliary!(previous_sub_stick_x, f32, 0.75);
    auxiliary!(previous_sub_stick_y, f32, 0.75);
    auxiliary!(flick_x, i32, 1);
    auxiliary!(flick_y, i32, 1);
    auxiliary!(command_life_max, u64, 1);
    auxiliary!(aerial_attack_kind, i32, 1);
    auxiliary!(flick_jump_enabled, bool, false);
    auxiliary!(perfect_no_reaction, bool, false);
    auxiliary!(damage_locked, bool, false);
    auxiliary!(paralyzed, bool, false);
    auxiliary!(received_critical_hit, bool, false);
    auxiliary!(critical_attack, bool, false);
    auxiliary!(attack_occurred, bool, false);
    auxiliary!(attack_power_multiplier, f32, 0.75);
    auxiliary!(attack_reaction_multiplier, f32, 0.75);
    auxiliary!(indirect_object_id, u64, 1);
    auxiliary!(previous_motion_frame, f32, 0.75);
    auxiliary!(motion_looped, bool, false);
    auxiliary!(hit_stop_active, bool, false);
    auxiliary!(special_stop, bool, false);
    auxiliary!(item_stop, bool, false);
    auxiliary!(other_stop, bool, false);
    auxiliary!(fighter_slow, bool, false);
    auxiliary!(fighter_slow_rate, f32, 0.75);
    auxiliary!(fighter_slow_skip, bool, false);
    auxiliary!(fighter_previous_slow_skip, bool, false);
    auxiliary!(situation_changed, bool, false);
    auxiliary!(motion_changing, bool, false);
    auxiliary!(motion_blend, bool, false);
    auxiliary!(motion_loop_flag, bool, false);
    auxiliary!(motion_flip, bool, false);
    auxiliary!(combo_count, u64, 1);
    auxiliary!(combo_input_enabled, bool, false);
    auxiliary!(catch_active, bool, false);
    auxiliary!(absolute_hit, bool, false);
    auxiliary!(status_power_multiplier, f32, 0.75);
    auxiliary!(status_power_addition, f32, 0.75);
    auxiliary!(damage_reaction_multiplier, f32, 0.75);
    auxiliary!(attack_scale_multiplier, f32, 0.75);
    auxiliary!(touch_flags, u64, 1);
    auxiliary!(ground_correction, i32, 1);
    auxiliary!(passable_check, bool, false);
    auxiliary!(ground_attached, bool, false);
    auxiliary!(cliff_attached, bool, false);
    auxiliary!(unclamped_stick_x, f32, 0.75);
    auxiliary!(unclamped_stick_y, f32, 0.75);
    auxiliary!(aerial_stick_x, f32, 0.75);
    auxiliary!(aerial_stick_y, f32, 0.75);
    auxiliary!(flick_direction_x, i32, 1);
    auxiliary!(flick_direction_y, i32, 1);
    auxiliary!(sub_flick_x, i32, 1);
    auxiliary!(sub_flick_y, i32, 1);
    auxiliary!(mini_jump_button, bool, false);
    auxiliary!(clatter_input, bool, false);
    auxiliary!(clatter_stop, bool, false);
    auxiliary!(damage_reaction, f32, slot as f32 + 3.0, slot: i32);
    pub unsafe fn previous_position(o: *mut Object) -> Vector2 { Vector2 { x: (*o).id as f32 - 1., y: 0. } }
    auxiliary!(stamina_mode, bool, false);
    auxiliary!(touch_moment_flags, u64, 1);
    auxiliary!(cliff_id, u32, 1);
    auxiliary!(floor_friction, f32, 0.75);
    auxiliary!(floor_vanishing, bool, false);
    pub unsafe fn energy_enabled(_: *mut Object, _: i32) -> bool { false }
    pub unsafe fn energy_suspended(_: *mut Object, _: i32) -> bool { false }
    pub unsafe fn holding_item(o: *mut Object, slot: i32) -> bool {
        assert_eq!(slot, 0);
        (*o).id == 1 && ITEM.get() != 0
    }
    auxiliary!(held_item_id, u64, ITEM.get() + slot as u64, slot: i32);
    auxiliary!(held_item_kind, i32, 6 + slot, slot: i32);
    auxiliary!(held_item_size, u64, 2 + slot as u64, slot: i32);
    auxiliary!(held_item_trait, u64, 7 + slot as u64, slot: i32);
    auxiliary!(held_item_hold_kind, u64, 3 + slot as u64, slot: i32);
    auxiliary!(attached_item_count, u64, 1);
    pub unsafe fn logged_attack_kind(_: u32) -> u64 { 1 }
    auxiliary!(normal_hit_frame, f32, motion_hash as f32 + alternate as u8 as f32,
        motion_hash: u64, alternate: bool);
    auxiliary!(cancel_frame, f32, motion_hash as f32 + alternate as u8 as f32,
        motion_hash: u64, alternate: bool);
    auxiliary!(param_float, f32, table as f32 + parameter as f32,
        table: u64, parameter: u64);
    auxiliary!(is_flag, bool, flag != 0, flag: i32);
    auxiliary!(transition_enabled, bool, term != 0, term: i32);
    auxiliary!(ground_touch, bool, mask == 0x8, mask: u32);
    auxiliary!(whole_hit_status, i32, index, index: i32);
    auxiliary!(check_button_on, bool, button != 0, button: i32);
    auxiliary!(get_stick_x, f32, -0.5);
    auxiliary!(get_stick_y, f32, 0.75);
    auxiliary!(game_command_flags, i32, if category == 3 { i32::MIN } else { category }, category: i32);
    auxiliary!(attack_infliction_now, bool, mask != 0, mask: i32);
    auxiliary!(attack_active, bool, slot == 0 && !alternate, slot: i32, alternate: bool);
    auxiliary!(hit_status, u64, index as u64, index: i32);
    auxiliary!(attack_part_size, u64, 1);
    auxiliary!(shield_parts, u64, u64::from(group == 0), group: i32);
    auxiliary!(shield_active, bool, part == 0 && group == 0, part: i32, group: i32);
    auxiliary!(reflector_parts, u64, u64::from(group == 0), group: i32);
    auxiliary!(reflector_active, bool, part == 0 && group == 0, part: i32, group: i32);
    auxiliary!(absorber_parts, u64, u64::from(group == 0), group: i32);
    auxiliary!(absorber_active, bool, part == 0 && group == 0, part: i32, group: i32);
    auxiliary!(attack_invalid_xlu, bool, slot == 0 && !secondary, slot: i32, secondary: bool);
    auxiliary!(attack_invalid_invincible, bool, slot == 0 && !secondary, slot: i32, secondary: bool);
    auxiliary!(shield_group_count, u64, 1);
    auxiliary!(reflector_group_count, u64, 0);
    auxiliary!(absorber_group_count, u64, 0);
    auxiliary!(search_active_part_count, u64, 0);
    auxiliary!(clatter_time, f32, kind as f32 + 12.0, kind: i32);
    auxiliary!(link_node_object_id, u64, kind as u64, kind: i32);
    pub unsafe fn stage_id() -> i32 {
        READS.with(|r| r.borrow_mut().push("stage_id"));
        STAGE.get()
    }
    pub unsafe fn article_exists(_: *mut Object, selector: i32) -> bool {
        selector == 25 && is_active(0x10000025)
    }
    pub unsafe fn article_active_count(_: *mut Object, _: i32) -> i32 { 2 }
    pub unsafe fn article_first(_: *mut Object, _: i32) -> *mut Object { module_accessor(0x10000025) }
    pub unsafe fn article_object_id(o: *mut Object) -> u64 { u64::from(battle_object_id(o)) }
    pub unsafe fn fighter_kind(_: u32) -> i32 {
        READS.with(|r| r.borrow_mut().push("fighter_kind"));
        6
    }
    pub unsafe fn previous_status(_: *mut Object, _: u32) -> i32 {
        READS.with(|r| r.borrow_mut().push("previous_status"));
        0
    }
    pub unsafe fn damage_percent(o: *mut Object, _: i32) -> f32 {
        READS.with(|r| r.borrow_mut().push("damage_percent"));
        STATUS_CHANGE_ON_DAMAGE_READ.with(|change| {
            if let Some((_, status)) = change.get().filter(|&(id, _)| id == (*o).id) {
                (*o).status = status;
                change.set(None);
            }
        });
        (*o).damage
    }
    pub unsafe fn speed_x(_: *mut Object, _: i32) -> f32 {
        READS.with(|r| r.borrow_mut().push("speed_x"));
        0.0
    }
    pub unsafe fn speed_y(_: *mut Object, _: i32) -> f32 {
        READS.with(|r| r.borrow_mut().push("speed_y"));
        0.0
    }
    pub unsafe fn is_link(_: *mut Object, slot: i32) -> bool {
        READS.with(|r| r.borrow_mut().push("is_link"));
        slot == 2 && LINKED.get()
    }
    pub unsafe fn work_float(_: *mut Object, key: i32) -> f32 {
        READS.with(|r| r.borrow_mut().push("work_float"));
        if INVALID_RESOURCES.with(|invalid| invalid.get()) && matches!(key, 0x6 | 0x8) {
            return f32::NAN;
        }
        match key {
            0x6 => 40.,
            0x8 => 50.,
            kirby_assist_core::fighters::native_states::work_ids::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_REACTION_FRAME => REACTION_FRAMES.with(Cell::get),
            _ => 12.,
        }
    }
    pub unsafe fn work_int(_: *mut Object, key: i32) -> i32 {
        READS.with(|r| r.borrow_mut().push("work_int"));
        if INVALID_RESOURCES.with(|invalid| invalid.get()) && matches!(key, 0x10000002 | 0x10000003) {
            return -1;
        }
        match key { 0x10000002 => 1, 0x10000003 => 2, _ => 4 }
    }
}
#[path = "."]
mod game_reader {
    pub(crate) use super::native;
    pub mod recorder {
        pub fn enabled() -> bool { super::super::CAPTURE_ENABLED.with(|e| e.get()) }
    }
    pub fn capture_geometry() {
        queries::finish(|details| {
            super::CAPTURED_GEOMETRY.with(|g| *g.borrow_mut() = (details.geometry.to_vec(), details.geometry_coverage));
        });
    }
    pub mod battle_capture {
        pub unsafe fn current(sample: &super::sampling::MatchSample) -> bool {
            super::reader::packet_fence().is_some_and(|(generation, _, _)| generation == sample.generation)
                && crate::live::observations::recording_active() == Some(true)
                && sample.stage_id.is_some_and(|id| super::native::stage_id() == id)
        }
    }
    #[path = "../../../crates/game_reader/src/game_reader/volume_layout.rs"]
    mod volume_layout;
    #[path = "../../../crates/game_reader/src/game_reader/memory.rs"]
    mod memory;
    #[path = "../../../crates/game_reader/src/game_reader/native_volumes.rs"]
    mod native_volumes;
    #[path = "../../../crates/game_reader/src/game_reader/objects.rs"]
    pub mod objects;
    #[path = "../../../crates/game_reader/src/game_reader/recording.rs"]
    pub mod recording;
    #[path = "../../../crates/game_reader/src/game_reader/frame_clock.rs"]
    mod native_clock;
    pub mod frame_clock {
        pub(crate) use super::native_clock::Clock;
        pub fn counter() -> Option<u32> { Some(crate::TICK.get()) }
    }
    #[path = "../../../crates/game_reader/src/game_reader/scene.rs"]
    mod native_scene;
    pub mod scene {
        pub use super::native_scene::ModeObservation;
        thread_local! {
            pub static MODE: std::cell::Cell<Option<ModeObservation>> = const { std::cell::Cell::new(None) };
        }
        pub fn current() -> Option<ModeObservation> { MODE.get() }
    }
    #[path = "../../../crates/game_reader/src/game_reader/reader.rs"]
    pub mod reader;
    #[path = "../../../crates/game_reader/src/game_reader/queries.rs"]
    pub mod queries;
    #[path = "../../../crates/game_reader/src/game_reader/articles.rs"]
    pub mod articles;
    pub mod items {
        pub fn collect(ids: &mut Vec<u32>) -> Result<(), ()> {
            ids.clear();
            ids.extend(0x40000001..=0x40000032);
            Ok(())
        }
    }
    #[path = "../../../crates/game_reader/src/game_reader/sampling.rs"]
    pub mod sampling;
}
use game_reader::sampling;
#[path = "support/opponent_clock.rs"]
mod opponent_clock;
mod live {
    pub static PLAYER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    pub mod controller {
        pub struct Controller {
            pub connected: u8,
        }
        pub unsafe fn selected_controller(
            wrapper: *mut std::ffi::c_void,
            index: i32,
            _: u32,
        ) -> Option<*mut Controller> {
            (index == 0 && !wrapper.is_null()).then_some(wrapper.cast())
        }
        pub unsafe fn connected(c: *mut Controller) -> u8 {
            (*c).connected
        }
    }
    pub mod native_params {
        pub const PARAM_GROUND_BRAKE: u64 = 0x0c8cc9db76;
        pub const PARAM_AIR_ACCEL_Y: u64 = 0xba18057d9;
        pub const PARAM_AIR_SPEED_Y_STABLE: u64 = 0x12ec5626fe;
    }
    pub mod observations {
        pub struct FighterResources {
            pub info: Option<crate::game_reader::sampling::FighterInfo>,
            pub stocks: Option<u64>, pub cpu: Option<bool>, pub hp: Option<(f32, f32)>,
        }
        pub unsafe fn fighter_resources(id: u32) -> FighterResources {
            super::super::READS.with(|r| r.borrow_mut().push("stock_count"));
            FighterResources { info: None, stocks: Some(u64::from(id)), cpu: Some(false), hp: None }
        }
        pub unsafe fn recording_total_fighter_count() -> Option<i32> {
            Some(super::super::WORLD.with(|world| world.borrow().len() as i32))
        }
        pub unsafe fn recording_active() -> Option<bool> {
            Some(super::super::READY.with(|r| r.get()))
        }
        pub unsafe fn battle_menu_ready_go() -> Option<bool> {
            Some(super::super::READY.with(|r| r.get()))
        }
        pub unsafe fn read_roster() -> Option<kirby_assist_core::shared::observations::battle_objects::ManagerRoster> {
            use kirby_assist_core::shared::observations::battle_objects::ManagerRoster;
            let mut roster = ManagerRoster::default();
            super::super::WORLD.with(|world| {
                for (i, object) in world.borrow().iter().enumerate() {
                    roster.entries[i].reason = if object.active { 8 } else { 3 };
                    if object.active {
                        roster.ids[i] = Some(object.id);
                    } else {
                        roster.missing += 1;
                    }
                }
            });
            Some(roster)
        }
        pub unsafe fn valid_local_route(id: u32, index: i32) -> bool {
            if index == 0 && id == 1 {
                match crate::CHANGE_ON_ROUTE_CHECK.take() {
                    Some((true, change)) => change(),
                    Some((false, change)) => crate::CHANGE_ON_ROUTE_CHECK.set(Some((true, change))),
                    None => {}
                }
                return true;
            }
            false
        }
    }
}
unsafe fn sample_mapper(wrapper: *mut std::ffi::c_void, index: i32) -> Option<game_reader::sampling::MatchSample> {
    game_reader::reader::sample_mapper(wrapper, index, &mut game_reader::reader::Reader::new())
}

fn read_fighter(id: u32) -> game_reader::sampling::FighterSample {
    unsafe { game_reader::reader::read_fighter(id) }.unwrap()
}

fn collect_objects() -> Vec<game_reader::sampling::ObjectSample> {
    let mut objects = Vec::new();
    unsafe { game_reader::objects::collect(&mut objects); }
    objects
}

fn reset() {
    game_reader::scene::MODE.set(None);
    STAGE.set(7);
    LINKED.set(true);
    TRAINING.set(false);
    WORLD.with(|w| {
        *w.borrow_mut() = vec![
            Box::new(native::Object {
                id: 1,
                damage: 10.0,
                stopped: false,
                active: true,
                status: 0,
            }),
            Box::new(native::Object {
                id: 2,
                damage: 20.0,
                stopped: true,
                active: true,
                status: kirby_assist_core::fighters::native_states::status::DAMAGE_FLY,
            }),
        ]
    });
    READS.with(|r| r.borrow_mut().clear());
    READY.with(|r| r.set(true));
    REACTION_FRAMES.with(|frames| frames.set(12.));
    INVALID_RESOURCES.with(|invalid| invalid.set(false));
    POSITION_OVERRIDE.with(|position| position.set(None));
    ATTACK_MODE.with(|mode| mode.set(0));
    STATUS_CHANGE_ON_DAMAGE_READ.with(|change| change.set(None));
    TRANSITIONING.with(|changing| changing.set(false));
    NEXT_STATUS.set(18);
    SITUATION.set(0);
    ITEM.set(0);
    game_reader::reader::invalidate();
    game_reader::objects::clear();
}
#[test]
fn mapper_discards_player_or_tick_changes_during_final_route_validation() {
    use std::sync::atomic::Ordering;
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let wrapper = (&mut controller as *mut live::controller::Controller).cast();
    for change in [
        (|| live::PLAYER.store(1, Ordering::Release)) as fn(),
        || TICK.set(78),
    ] {
        let mut reader = game_reader::reader::Reader::new();
        reader.tick = Some(77);
        // The first route check chooses the local fighter. The second commits it.
        CHANGE_ON_ROUTE_CHECK.set(Some((false, change)));
        let rejected = unsafe { game_reader::reader::sample_mapper(wrapper, 0, &mut reader) };
        live::PLAYER.store(0, Ordering::Release);
        TICK.set(77);
        assert!(rejected.is_none());
        assert!(game_reader::reader::latest().is_none());
    }
    assert!(unsafe { sample_mapper(wrapper, 0) }.is_some());
}

#[test]
fn callback_publication_is_isolated_from_another_reader_thread() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let wrapper = (&mut controller as *mut live::controller::Controller).cast();
    let sample = unsafe { sample_mapper(wrapper, 0) }.unwrap();
    let fence = game_reader::reader::packet_fence().unwrap();
    std::thread::spawn(|| {
        assert!(game_reader::reader::latest().is_none());
        assert!(game_reader::reader::packet_fence().is_none());
        game_reader::reader::invalidate();
    }).join().unwrap();
    assert_eq!(game_reader::reader::packet_fence(), Some(fence));
    assert_eq!(game_reader::reader::latest().unwrap().identity(), sample.identity());
}

#[test]
fn incomplete_manager_roster_keeps_verified_opponents_without_inventing_a_duel() {
    let _lock = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let wrapper = (&mut controller as *mut live::controller::Controller).cast();
    assert!(unsafe { sample_mapper(wrapper, 0) }.is_some());
    WORLD.with(|world| {
        world.borrow_mut().push(Box::new(native::Object {
            id: 3, damage: 0., stopped: false, active: false, status: 0,
        }));
    });
    READS.with(|reads| reads.borrow_mut().clear());
    for _ in 0..30 {
        let local = unsafe { sample_mapper(wrapper, 0) }.unwrap();
        assert_eq!(local.local, 1);
        assert!(local.fighter(1, local.captured).is_some());
        assert_eq!(local.context.unresolved_entries, 1);
        assert_eq!(local.combat_roster(local.captured).unwrap()[1], Some(2));
        assert!(local.opponent_sample(None).is_none());
        assert_eq!(local.opponent_sample(Some(2)).unwrap().id, 2);
        assert!(local.fighter(2, local.captured).is_some());
    }
    WORLD.with(|world| world.borrow_mut()[0].active = false);
    assert!(unsafe { sample_mapper(wrapper, 0) }.is_none());
    assert!(game_reader::reader::latest().is_none());
    assert!(game_reader::reader::packet_fence().is_none());
    WORLD.with(|world| world.borrow_mut()[0].active = true);
    WORLD.with(|world| world.borrow_mut()[2].active = true);
    let restored = unsafe { sample_mapper(wrapper, 0) }.unwrap();
    assert_eq!(restored.roster_ids[..3], [Some(1), Some(2), Some(3)]);
    assert!(restored.opponent_clock(None).is_none());
    assert_eq!(restored.opponent_sample(Some(3)).unwrap().id, 3);
    assert!(restored.opponent_sample(Some(1)).is_none());
    assert!(restored.opponent_sample(Some(4)).is_none());
    assert!(restored.opponent_sample(None).is_none());
    let mut partial = restored;
    partial.fighters[2] = None;
    assert!(partial.opponent_sample(None).is_none());
    assert!(partial.opponent_sample(Some(3)).is_none());
    partial.roster_ids[2] = None;
    assert_eq!(partial.opponent_sample(None).unwrap().id, 2);
}

#[test]
fn battle_capture_records_opponent_damage_facts_without_policy_demand_and_reuses_reads() {
    let _lock = TEST_LOCK.lock().unwrap();
    reset();
    CAPTURE_ENABLED.with(|enabled| enabled.set(true));
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    let _lease = game_reader::reader::SampleLease::install(Some(sample));
    READS.with(|reads| reads.borrow_mut().clear());
    unsafe { game_reader::queries::capture_recording_details(&sample); }
    game_reader::queries::observations(|queries, coverage| {
        assert_eq!(coverage.query_dropped, 0);
        assert!(queries.iter().any(|q| q.query == 47 && q.value == 0.5_f32.to_bits() as u64));
        assert!(queries.iter().any(|q| q.query == 48 && q.value == u64::MAX));
        assert!(READS.with(|reads| reads.borrow().contains(&"world_move_seed")));
        for id in [1, 2] {
            assert!(!queries.iter().any(|q| q.object == id && q.query == 14), "clatter only applies to capture states");
            assert!(queries.iter().any(|q| q.object == id && q.query == 46 && q.value == 3));
            assert!(queries.iter().any(|q| q.object == id && q.query == 49 && q.value == 0));
            assert!(queries.iter().any(|q| q.object == id && q.query == 50 && q.value == 6));
            assert!(queries.iter().any(|q| q.object == id && q.query == 3));
            let buttons: Vec<_> = queries.iter().filter(|q| q.object == id && q.query == 42).collect();
            assert_eq!(buttons.iter().map(|q| q.args[0]).collect::<Vec<_>>(), (0..18).collect::<Vec<u64>>());
            assert!(buttons.iter().all(|q| q.value_type == 1 && q.value == (q.args[0] != 0) as u64));
            for (query, value) in [(43, -0.5_f32), (44, 0.75_f32)] {
                let q = queries.iter().find(|q| q.object == id && q.query == query).unwrap();
                assert_eq!(q.value_type, 4);
                assert_eq!(q.value, value.to_bits() as u64);
            }
            let commands: Vec<_> = queries.iter().filter(|q| q.object == id && q.query == 45).collect();
            assert_eq!(commands.iter().map(|q| q.args[0]).collect::<Vec<_>>(), [0, 1, 2, 3]);
            assert_eq!(commands[3].value, i32::MIN as u64);
        }
        for query in [38, 39, 5] {
            assert!(queries.iter().any(|q| q.object == 2 && q.query == query));
            assert!(!queries.iter().any(|q| q.object == 1 && q.query == query));
        }
    });
    // Assistance must reuse the recorder's contact facts within the same lease.
    READS.with(|reads| reads.borrow_mut().clear());
    unsafe {
        let opponent = native::module_accessor(2);
        assert_eq!(game_reader::queries::attack_status_contact_mask(opponent), 6);
        assert_eq!(game_reader::queries::kinetic_type(opponent), 3);
        assert_eq!(game_reader::queries::clatter_time(opponent, 0), 12.);
        assert_eq!(game_reader::queries::clatter_time(opponent, 0), 12.);
    }
    READS.with(|reads| {
        let reads = reads.borrow();
        assert!(!reads.contains(&"kinetic_type"));
        assert_eq!(reads.iter().filter(|&&name| name == "clatter_time").count(), 1);
    });
    game_reader::capture_geometry();
    CAPTURED_GEOMETRY.with(|g| {
        let (details, coverage) = &*g.borrow();
        assert_eq!(details.iter().filter(|d| matches!(d.kind, 4 | 5)).count(), 4);
        assert_eq!(coverage.dropped, 0);
        for id in [1, 2] {
            for kind in [4, 5] {
                let detail = details.iter().find(|d| d.object == id && d.kind == kind).unwrap();
                assert_eq!(detail.availability, 4);
                assert_eq!((detail.node, detail.ints[0], detail.args), (0, 0, [0; 2]));
            }
        }
    });
}

#[test]
fn battle_capture_preserves_independent_facts_when_battle_bundle_is_absent() {
    let _lock = TEST_LOCK.lock().unwrap();
    reset();
    CAPTURE_ENABLED.with(|enabled| enabled.set(true));
    let mut controller = live::controller::Controller { connected: 1 };
    let mut sample = unsafe { sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    sample.fighters.iter_mut().flatten().find(|fighter| fighter.id == 1).unwrap().additional.battle = None;
    let _lease = game_reader::reader::SampleLease::install(Some(sample));
    unsafe { game_reader::queries::capture_recording_details(&sample); }
    game_reader::queries::observations(|queries, coverage| {
        assert_eq!(coverage.query_dropped, 0);
        use game_reader::recording::Query;
        for query in [Query::PosZ, Query::Scale, Query::MotionEndFrame, Query::CancelEnabled, Query::PassableGround] {
            assert!(queries.iter().any(|q| q.object == 1 && q.query == query as u16));
            assert!(!queries.iter().any(|q| q.object == 2 && q.query == query as u16));
        }
        for id in [1, 2] {
            let masks: Vec<_> = queries.iter().filter(|q| q.object == id && q.query == Query::AttackInflictionNow as u16)
                .map(|q| q.args[0]).collect();
            assert_eq!(masks, [1, 2, 4, 8, 16, 32, 64]);
        }
        let attacks: Vec<_> = queries.iter().filter(|q| q.object == 1 && q.query == 9).collect();
        assert_eq!(attacks.len(), 8);
        assert!(attacks.iter().all(|q| q.args[1] == 0));
    });
}

#[test]
fn battle_capture_skips_disabled_logging_and_missing_leases() {
    let _lock = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    let lease = game_reader::reader::SampleLease::install(Some(sample));
    READS.with(|reads| reads.borrow_mut().clear());
    CAPTURE_ENABLED.with(|enabled| enabled.set(false));
    unsafe { game_reader::queries::capture_recording_details(&sample); }
    assert!(READS.with(|reads| reads.borrow().is_empty()));
    CAPTURE_ENABLED.with(|enabled| enabled.set(true));
    drop(lease);
    let _lease = game_reader::reader::SampleLease::install(None);
    assert!(!game_reader::reader::complete());
    assert!(game_reader::reader::current().is_none());
    assert!(READS.with(|reads| reads.borrow().is_empty()));
}

#[test]
fn battle_capture_does_not_query_lifecycle_opponents() {
    let _lock = TEST_LOCK.lock().unwrap();
    reset();
    CAPTURE_ENABLED.with(|enabled| enabled.set(true));
    let mut controller = live::controller::Controller { connected: 1 };
    let mut sample = unsafe { sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    for status in [kirby_assist_core::fighters::native_states::status::DEAD,
        kirby_assist_core::fighters::native_states::status::REBIRTH] {
        sample.fighters.iter_mut().flatten().find(|fighter| fighter.id == 2).unwrap().status = status;
        let _lease = game_reader::reader::SampleLease::install(Some(sample));
        unsafe { game_reader::queries::capture_recording_details(&sample); }
        game_reader::queries::observations(|queries, _| {
            assert!(queries.iter().any(|query| query.object == 1));
            // Entry resources survive a KO, but there must be no live control or movement queries.
            assert!(queries.iter().any(|query| query.object == 2 && query.query == 54));
            assert!(!queries.iter().any(|query| query.object == 2 && matches!(query.query, 42..=46)));
        });
    }
}

#[test]
fn independent_object_tracker_validates_categories_and_removes_inactive_objects() {
    let _lock = TEST_LOCK.lock().unwrap();
    reset();
    for id in [0x10000001, 0x40000001] {
        WORLD.with(|w| w.borrow_mut().push(Box::new(native::Object {
            id, damage: 0., stopped: false, active: true, status: 4,
        })));
        unsafe { game_reader::objects::remember(native::module_accessor(id)); }
    }
    unsafe { game_reader::objects::remember(native::module_accessor(1)); }
    let collected = collect_objects();
    assert_eq!(collected.len(), 2);
    assert!(collected.iter().all(|object| object.active_attacks == 1));
    WORLD.with(|w| w.borrow_mut().iter_mut().find(|o| o.id == 0x10000001).unwrap().active = false);
    assert_eq!(collect_objects().len(), 1);
    game_reader::reader::invalidate();
    assert_eq!(collect_objects().len(), 1);
    game_reader::objects::clear();
    assert_eq!(collect_objects().len(), 0);
}

#[test]
fn attack_commands_keep_order_and_source_ticks_and_cannot_cross_battles() {
    use game_reader::{objects::{push_command, Command}, recording::Query};
    let _lock = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    let _lease = game_reader::reader::SampleLease::install(Some(sample));
    let command = Command { id: 2, generation: sample.generation, tick: Some(0), time: Instant::now(),
        dead_range: Some([-100., 100., 80., -80.]) };
    push_command(Command { generation: sample.generation.wrapping_sub(1), ..command });
    push_command(command);
    push_command(Command { id: 1, tick: None, dead_range: None, ..command });
    game_reader::queries::capture_commands(&sample);
    game_reader::queries::capture_commands(&sample);
    game_reader::queries::observations(|queries, _| {
        let events: Vec<_> = queries.iter().filter(|q| q.query == Query::AttackCommandSource as u16)
            .map(|q| (q.object, q.args[0], q.args[2], q.args[3])).collect();
        assert_eq!(events, [(2, 0, 1, 0), (1, 1, 0, 0)]);
        assert_eq!(queries.iter().filter(|q| q.query == Query::DeadRangeComponent as u16).count(), 4);
    });
}

#[test]
fn a_command_burst_is_bounded_and_omissions_are_reported_once() {
    use game_reader::{objects::{push_command, Command}, recording::Query};
    let _lock = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    let _lease = game_reader::reader::SampleLease::install(Some(sample));
    let command = Command { id: 1, generation: sample.generation, tick: Some(2), time: Instant::now(), dead_range: None };
    for _ in 0..500 { push_command(command); }
    game_reader::queries::capture_commands(&sample);
    game_reader::queries::capture_commands(&sample);
    game_reader::queries::observations(|queries, coverage| {
        let commands = queries.iter().filter(|q| q.query == Query::AttackCommandSource as u16).count();
        assert!(commands > 0 && coverage.query_dropped > 0);
        assert_eq!(commands + coverage.query_dropped as usize, 500);
    });
}

#[test]
fn articles_are_discovered_without_an_attack_hook_and_deduplicated() {
    let _lock = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    let _lease = game_reader::reader::SampleLease::install(Some(sample));
    WORLD.with(|w| w.borrow_mut().push(Box::new(native::Object {
        id: 0x10000025, damage: 0., stopped: false, active: true, status: 4,
    })));
    let mut sources = vec![];
    unsafe { game_reader::queries::include_active_sources(&mut sources); }
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].id, 0x10000025);
    assert_eq!(sources[0].generation, 0);
    let mut entries = Vec::new();
    unsafe { game_reader::articles::scan(&sample, |article| entries.push(article)); }
    assert_eq!(entries[0].selector, 25);
    assert_eq!(entries[0].count, 2);
    assert_eq!(entries[0].fighter, 1);
    assert_eq!(entries[0].weapon, Some(0x10000025));
    unsafe { game_reader::queries::capture_articles(&sample, &entries[..1]); }
    game_reader::queries::observations(|queries, coverage| {
        use game_reader::recording::Query;
        let values = |key: Query| queries.iter().filter(|q| q.query == key as u16)
            .map(|q| (q.object, q.args[0], q.value)).collect::<Vec<_>>();
        assert_eq!(values(Query::ArticleCount), [(1, 25, 2)]);
        assert_eq!(values(Query::ArticleIdentity), [(1, 25, 0x10000025)]);
        assert_eq!(coverage.unavailable_queries, 1);
    });
}

#[test]
fn item_scan_reaches_the_last_item_and_preserves_attack_generations() {
    use kirby_assist_core::shared::observations::projectiles::ProjectileKey;
    let _lock = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    let _lease = game_reader::reader::SampleLease::install(Some(sample));
    for id in 0x40000001..=0x40000032 {
        WORLD.with(|w| w.borrow_mut().push(Box::new(native::Object {
            id, damage: 0., stopped: false, active: true, status: 4,
        })));
    }
    let tracked = ProjectileKey { id: 0x40000025, generation: 17 };
    let mut sources = vec![tracked];
    unsafe { game_reader::queries::include_active_sources(&mut sources); }
    assert_eq!(sources.len(), 50);
    assert_eq!(sources[0], tracked);
    assert_eq!(sources.last().unwrap().id, 0x40000032);
    assert!(sources[1..].iter().all(|key| key.id != tracked.id && key.generation == 0));
}

#[test]
fn recorded_attacks_include_weapons_and_items_but_skip_a_changed_owner() {
    let _lock = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    let _lease = game_reader::reader::SampleLease::install(Some(sample));
    for id in [0x10000001, 0x40000001, 0x10000002] {
        WORLD.with(|w| w.borrow_mut().push(Box::new(native::Object {
            id, damage: 0., stopped: false, active: true, status: 4,
        })));
        unsafe { game_reader::objects::remember(native::module_accessor(id)); }
    }
    let mut objects = collect_objects();
    assert_eq!(objects.len(), 3);
    objects[0].owner += 1;
    ATTACK_MODE.with(|mode| mode.set(1));
    unsafe { game_reader::queries::capture_object_attacks(&sample, &objects); }
    game_reader::queries::observations(|queries, _| {
        use game_reader::recording::Query;
        let sources = |key: Query| queries.iter().filter(|q| q.query == key as u16)
            .map(|q| q.object).collect::<Vec<_>>();
        assert_eq!(sources(Query::WeaponLife), [0x10000002]);
        assert_eq!(sources(Query::WeaponFounder), [0x10000002]);
        assert_eq!(sources(Query::WeaponActiveGlobalFrame), [0x10000002]);
        assert_eq!(sources(Query::WeaponSwallowed), [0x10000002]);
        // The fixture reports kind 6, Mii Swordfighter's Wave.
        let floats: Vec<_> = queries.iter().filter(|q| q.query == Query::WeaponInstanceFloat as u16)
            .map(|q| (q.object, q.args[0], q.args[1])).collect();
        assert_eq!(floats, (3..=7).map(|key| (0x10000002, key, 6)).collect::<Vec<_>>());
        assert!(sources(Query::WeaponInstanceFlag).is_empty());
        assert_eq!(sources(Query::ItemLifeTime), [0x40000001]);
        assert_eq!(sources(Query::ReflectionCount), [0x40000001, 0x10000002]);
        assert_eq!(sources(Query::ReflectionObjectId), [0x40000001, 0x10000002]);
        assert_eq!(sources(Query::AttackTargetCategory), [0x40000001, 0x10000002]);
        assert_eq!(sources(Query::AttackAttribute), [0x40000001, 0x10000002]);
        assert!(queries.iter().filter(|q| q.query == Query::AttackAttribute as u16)
            .all(|q| q.value == 0x123456789a));
    });
    game_reader::capture_geometry();
    CAPTURED_GEOMETRY.with(|g| {
        let data = g.borrow();
        let ids: Vec<_> = data.0.iter().filter(|g| g.kind == 1 && g.availability == 1)
            .map(|g| g.object).collect();
        assert_eq!(ids, [0x40000001, 0x10000002]);
    });
}

#[test]
fn reader_rejects_a_local_status_change_during_capture() {
    use kirby_assist_core::fighters::native_states::status;

    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let wrapper = (&mut controller as *mut live::controller::Controller).cast();
    assert!(unsafe { sample_mapper(wrapper, 0) }.is_some());

    STATUS_CHANGE_ON_DAMAGE_READ.with(|change| change.set(Some((1, status::DAMAGE))));
    assert!(unsafe { sample_mapper(wrapper, 0) }.is_none());
    assert!(game_reader::reader::latest().is_none());

    let next = unsafe { sample_mapper(wrapper, 0) }.unwrap();
    assert_eq!(next.fighter(1, Instant::now()).unwrap().status, status::DAMAGE);
}

#[test]
fn reader_samples_all_fighters_and_reuses_only_within_the_mapper_lease() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe {
        sample_mapper(
            (&mut controller as *mut live::controller::Controller).cast(),
            0,
        )
    }
    .unwrap();
    assert_eq!(sample.fighters.iter().flatten().count(), 2);
    let enemy = sample.fighter(2, Instant::now()).unwrap();
    assert_eq!(enemy.hitstop, Some(3));
    assert_eq!(enemy.reaction, Some(12.0));
    assert!(enemy.capture);
    assert_eq!(sample.fighter(1, Instant::now()).unwrap().hitstop, None);
    let object = unsafe { native::module_accessor(2) };
    let before = READS.with(|r| r.borrow().len());
    {
        let _lease = game_reader::reader::SampleLease::install(Some(sample));
        unsafe {
            assert_eq!(game_reader::reader::damage_percent(object, 0), 20.0);
            assert_eq!(game_reader::reader::motion_frame(object), 2.0);
            assert_eq!(game_reader::reader::hitstop_remaining(object), 3);
            assert!(game_reader::reader::is_link(object, 2));
        }
        assert_eq!(READS.with(|r| r.borrow().len()), before);
    }
    unsafe {
        game_reader::reader::damage_percent(object, 0);
    }
    assert_eq!(READS.with(|r| r.borrow().len()), before);
    assert!(!game_reader::reader::complete());
    assert!(game_reader::reader::counts()
        .iter()
        .any(|c| c.name == "damage_percent" && c.native >= 2 && c.reused >= 1));
}
#[test]
fn new_updates_refresh_values_and_loading_or_disconnect_revokes_the_snapshot() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let wrapper = (&mut controller as *mut live::controller::Controller).cast();
    let first = unsafe { sample_mapper(wrapper, 0) }.unwrap();
    WORLD.with(|w| w.borrow_mut()[1].damage = 35.0);
    let next = unsafe { sample_mapper(wrapper, 0) }.unwrap();
    assert_ne!(next.identity(), first.identity());
    assert_eq!(next.identity().generation, first.identity().generation);
    assert_eq!(next.fighter(2, Instant::now()).unwrap().damage, 35.0);
    assert!(next
        .fighter(2, next.captured + Duration::from_millis(36))
        .is_none());
    READY.with(|r| r.set(false));
    assert!(unsafe { sample_mapper(wrapper, 0) }.is_none());
    assert!(game_reader::reader::latest().is_none());
    READY.with(|r| r.set(true));
    controller.connected = 0;
    assert_eq!(controller.connected, 0);
    assert!(unsafe { sample_mapper(wrapper, 0) }.is_none());
}
#[test]
fn invalid_fighter_keeps_only_identity_in_the_shared_frame() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    WORLD.with(|w| w.borrow_mut()[1].damage = f32::NAN);
    let mut reader = game_reader::reader::Reader::new();
    let sample = unsafe { reader.read(None) }.unwrap();
    assert!(sample.fighters[0].unwrap().has_combat_state());
    assert!(!sample.fighters[1].unwrap().has_combat_state());
    assert_eq!(sample.roster_ids[..2], [Some(1), Some(2)]);
}

#[test]
fn unknown_situations_cannot_establish_combat_candidates_or_opponent_clocks() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut sample = unsafe { game_reader::reader::Reader::new().read(Some(0)) }.unwrap();
    sample.fighters[1].as_mut().unwrap().team = 1;
    for situation in [-1, 3, i32::MAX] {
        sample.fighters[1].as_mut().unwrap().situation = situation;
        assert!(!sample.fighters[1].unwrap().has_combat_state());
        assert_eq!(sample.combat_roster(sample.captured).unwrap()[1], None);
        assert!(sample.opponent_clock(Some(2)).is_none());
    }
    for situation in [0, 1, 2] {
        sample.fighters[1].as_mut().unwrap().situation = situation;
        assert!(sample.fighters[1].unwrap().has_combat_state());
        assert_eq!(sample.combat_roster(sample.captured).unwrap()[1], Some(2));
    }
}

#[test]
fn production_hook_samples_before_assistance_gates_and_does_not_resample_from_commands() {
    let source = include_str!("../../../crates/game_reader/src/live.rs");
    let mapper = source.split_once("unsafe fn map_controls(").unwrap().1
        .split_once("\n}").unwrap().0;
    let sample = mapper.find("game::sample_mapper(").expect("missing mapper sample");
    let base = mapper.find("baseline(index, sample.as_ref(), true)").unwrap();
    let lease = mapper.find("game::SampleLease::install(sample)").expect("missing sample lease");
    let assist = mapper.find("callback(index, report.cast(), mapped.cast(), &base").unwrap();
    assert!(sample < base && base < lease && lease < assist);
    let commands = source.split_once("unsafe fn observe_commands(").unwrap().1
        .split_once("\n}").unwrap().0;
    for forbidden in ["sample_mapper(", "SampleLease::install", "observation::collect(", "install_hooks!", "RUNTIME_ENABLED"] {
        assert!(!commands.contains(forbidden), "command hook must not use {forbidden}");
    }
    let common = source.split_once("fn common(").unwrap().1;
    assert!(common.find("ONCE.swap(true").unwrap()
        < common.find("install_hooks!(observe_commands, map_controls)").unwrap());
}

#[test]
fn copied_baseline_keeps_capture_age_and_expires_across_collection() {
    let reader = include_str!("../../../crates/game_reader/src/live.rs");
    assert!(reader.contains("b.age_us = s.captured.elapsed().as_micros() as u64"));
    let client = include_str!("../../kirby_assist/src/reader_client.rs");
    let lease = client.split_once("impl Lease {").unwrap().1;
    assert!(lease.contains("now.checked_sub(Duration::from_micros(b.age_us))"));
    assert!(lease.contains("VALID.set(b.sampled == 1)"));
    let drop = lease.split_once("impl Drop for Lease").unwrap().1.split_once("\n}").unwrap().0;
    assert!(drop.contains("FRAME.replace(None)") && drop.contains("invalidate()"));
    let complete = client.split_once("fn with_current<T>").unwrap().1;
    assert!(complete.contains("VALID.get()") && complete.contains("captured.elapsed() <= ")
        && complete.contains("SNAPSHOT_LIFETIME"));
    assert!(client.contains(".then(|| read(base, *captured))"));
    let evaluate = include_str!("../../kirby_assist/src/live/evaluate.rs");
    let current = evaluate.find("game::with_current(").unwrap();
    let collect = evaluate.find("game::snapshot(request)").unwrap();
    let recheck = evaluate.find("result.filter(|_| game::complete())").unwrap();
    let use_response = evaluate.find("response.own").unwrap();
    assert!(current < collect && collect < recheck && recheck < use_response);
    assert!(evaluate[recheck..use_response].contains("game::invalidate()"));
}

#[test]
fn stale_baseline_does_not_read_memory_and_nonbaseline_keys_stay_in_acquisition() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let sample = unsafe { game_reader::reader::Reader::new().read(Some(0)) }.unwrap();
    let object = unsafe { native::module_accessor(1) };
    {
        let _lease = game_reader::reader::SampleLease::install(Some(sample));
        let before = READS.with(|r| r.borrow().len());
        unsafe {
            game_reader::reader::damage_percent(object, 1);
        }
        assert_eq!(READS.with(|r| r.borrow().len()), before + 1);
    }
    let mut stale = sample;
    stale.captured = Instant::now() - Duration::from_millis(40);
    let _lease = game_reader::reader::SampleLease::install(Some(stale));
    WORLD.with(|w| w.borrow_mut()[0].damage = 55.0);
    let before = READS.with(|r| r.borrow().len());
    assert!(unsafe { game_reader::reader::damage_percent(object, 0) }.is_nan());
    assert_eq!(READS.with(|r| r.borrow().len()), before);
    assert!(!game_reader::reader::complete());
}

#[test]
fn decision_modules_only_consume_copied_facts() {
    let source = include_str!("../../kirby_assist/src/live/evaluate/decisions.rs");
    assert!(!source.contains("game::"));
    assert!(!source.contains("unsafe fn"));
    assert!(!source.contains("crate::game_reader"));
}

#[test]
fn auxiliary_queries_share_exact_keys_and_refresh_at_lease_boundaries() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    let object = unsafe { native::module_accessor(1) };
    let before = READS.with(|r| r.borrow().len());
    {
        let _lease = game_reader::reader::SampleLease::install(Some(sample));
        for _ in 0..8 {
            assert_eq!(unsafe { game_reader::queries::param_float(object, 10, 2) }, 12.);
        }
        assert_eq!(unsafe { game_reader::queries::param_float(object, 10, 3) }, 13.);
        assert_eq!(READS.with(|r| r.borrow().len()), before + 2);
        assert!(game_reader::reader::complete());
        game_reader::queries::observations(|queries, coverage| {
            assert_eq!(queries.len(), 2);
            assert_eq!(queries[0].object, 1);
            assert_eq!(queries[0].update, sample.update);
            assert!(queries[0].captured >= sample.captured);
            assert_eq!((queries[0].query, queries[0].value_type), (4, 4));
            assert_eq!(queries[0].args, [10, 2, 0, 0, 0]);
            assert_eq!(queries[0].value, 12f32.to_bits() as u64);
            assert_eq!(coverage.scope, 1, "only query data exists before recorder flush");
        });
    }
    {
        let _lease = game_reader::reader::SampleLease::install(Some(sample));
        assert_eq!(unsafe { game_reader::queries::param_float(object, 10, 2) }, 12.);
        assert_eq!(READS.with(|r| r.borrow().len()), before + 3);
    }
    assert!(unsafe { game_reader::queries::param_float(std::ptr::null_mut(), 10, 2) }.is_nan());
    assert_eq!(READS.with(|r| r.borrow().len()), before + 3);
}

#[test]
fn exact_launch_vulnerability_and_attacker_queries_do_not_add_native_reads() {
    use kirby_assist_core::fighters::native_states::work_ids::*;
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    let object = unsafe { native::module_accessor(1) };
    let _lease = game_reader::reader::SampleLease::install(Some(sample));
    let before = READS.with(|r| r.borrow().len());
    for _ in 0..2 {
        unsafe {
            game_reader::reader::work_float(object, FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_SPEED_RESERVED_X);
            game_reader::reader::work_float(object, FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_SPEED_RESERVED_Y);
            assert_eq!(game_reader::reader::work_int(object, FIGHTER_INSTANCE_WORK_ID_INT_SUCCEED_ATTACKER_ENTRY_ID), 4);
            game_reader::queries::hit_status(object, 0);
        }
    }
    assert_eq!(READS.with(|r| r.borrow().len()), before + 3);
    game_reader::queries::observations(|queries, _| {
        let actual: Vec<_> = queries.iter().map(|q| (q.query, q.value_type, q.args)).collect();
        assert_eq!(actual, vec![
            (38, 4, [FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_SPEED_RESERVED_X as u64, 0, 0, 0, 0]),
            (39, 4, [FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_SPEED_RESERVED_Y as u64, 0, 0, 0, 0]),
            (40, 3, [0; 5]),
        ]);
    });
}

#[test]
fn missing_assist_facts_do_not_add_controller_data_to_query_capture() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    CAPTURE_ENABLED.set(true);
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { sample_mapper(std::ptr::addr_of_mut!(controller).cast(), 0) }.unwrap();
    let _lease = game_reader::reader::SampleLease::install(Some(sample));
    assert!(unsafe { game_reader::queries::scale(std::ptr::null_mut()) }.is_nan());
    assert!(!game_reader::reader::complete());
    game_reader::queries::finish(|batch| {
        assert!(batch.controllers.is_empty());
        assert_eq!(batch.coverage.controller_dropped, 0);
    });
}

#[test]
fn nested_leases_restore_outer_snapshot_and_rejection_state() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    let object = unsafe { native::module_accessor(1) };
    let _outer = game_reader::reader::SampleLease::install(Some(sample));
    assert_eq!(unsafe { game_reader::reader::damage_percent(object, 0) }, 10.);
    {
        let _inner = game_reader::reader::SampleLease::install(None);
        assert!(unsafe { game_reader::queries::scale(object) }.is_nan());
        assert!(!game_reader::reader::complete());
        game_reader::queries::finish(|batch| assert!(batch.controllers.is_empty()));
    }
    assert!(game_reader::reader::complete());
    assert_eq!(unsafe { game_reader::reader::damage_percent(object, 0) }, 10.);
    assert!(unsafe { game_reader::queries::scale(std::ptr::null_mut()) }.is_nan());
    {
        let _inner = game_reader::reader::SampleLease::install(Some(sample));
        assert!(game_reader::reader::complete());
    }
    assert!(!game_reader::reader::complete());
}

#[test]
fn spatial_queries_are_copied_deduplicated_and_invalidated_without_native_reads() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    let object = unsafe { native::module_accessor(1) };
    let origin = native::Vector2 { x: 1., y: 2. };
    let delta = native::Vector2 { x: 3., y: 4. };
    let point = native::Vector3 { x: 1., y: 2., z: 3. };
    let before = READS.with(|r| r.borrow().len());
    let _lease = game_reader::reader::SampleLease::install(Some(sample));
    for _ in 0..8 {
        assert_eq!(unsafe { game_reader::queries::ray_check(object, &origin, &delta, false) }, 10);
        assert_eq!(unsafe { game_reader::queries::check_dead_area(&point) }, 6);
    }
    assert_eq!(READS.with(|r| r.borrow().len()), before + 2);
    assert_eq!(unsafe { game_reader::queries::ray_check(object, &origin, &delta, true) }, 11);
    assert_eq!(READS.with(|r| r.borrow().len()), before + 3);
    let invalid = native::Vector2 { x: f32::NAN, y: 0. };
    assert_eq!(unsafe { game_reader::queries::ray_check(object, &invalid, &delta, false) }, 0);
    assert_eq!(READS.with(|r| r.borrow().len()), before + 3);
    assert!(!game_reader::reader::complete());
}

#[test]
fn repeated_reads_have_no_scalar_ray_or_joint_quota() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { sample_mapper(
        (&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    let object = unsafe { native::module_accessor(1) };
    let _sample = game_reader::reader::SampleLease::install(Some(sample));
    let delta = native::Vector2 { x: 0., y: -6. };
    let local = native::Vector3 { x: 1., y: 2., z: 3. };
    for index in 0..600 {
        let origin = native::Vector2 { x: index as f32, y: 2. };
        let mut world = native::Vector3 { x: 0., y: 0., z: 0. };
        unsafe {
            assert_eq!(game_reader::queries::param_float(object, 1, index), (index + 1) as f32);
            assert_ne!(game_reader::queries::ray_check(object, &origin, &delta, true), 0);
            game_reader::queries::joint_position(object, index, &local, &mut world, true);
            assert!(world.x.is_finite());
        }
    }
    assert!(game_reader::reader::complete());
}

#[test]
fn full_query_cache_does_not_evict_or_replay_overflow_and_stale_reads_are_rejected() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    let object = unsafe { native::module_accessor(1) };
    {
        let _lease = game_reader::reader::SampleLease::install(Some(sample));
        let capacity = 1024u64;
        for key in 0..capacity {
            assert_eq!(unsafe { game_reader::queries::param_float(object, 1, key) }, (key + 1) as f32);
        }
        let before = READS.with(|r| r.borrow().len());
        assert_eq!(unsafe { game_reader::queries::param_float(object, 1, 0) }, 1.);
        assert_eq!(READS.with(|r| r.borrow().len()), before);
        for _ in 0..2 {
            assert_eq!(unsafe { game_reader::queries::param_float(object, 1, capacity) }, (capacity + 1) as f32);
        }
        assert_eq!(READS.with(|r| r.borrow().len()), before + 2);
        game_reader::queries::observations(|queries, coverage| {
            assert_eq!(queries.len(), capacity as usize + 2);
            assert_eq!(coverage.query_dropped, 0);
        });
    }
    let stale = game_reader::sampling::MatchSample { captured: Instant::now() - Duration::from_millis(40), ..sample };
    let _lease = game_reader::reader::SampleLease::install(Some(stale));
    let before = READS.with(|r| r.borrow().len());
    assert!(unsafe { game_reader::queries::scale(object) }.is_nan());
    assert!(!unsafe { game_reader::queries::transition_enabled(object, 1) });
    assert_eq!(READS.with(|r| r.borrow().len()), before);
    assert!(game_reader::reader::current().is_none());
}

#[test]
fn geometry_queries_require_a_reader_lease_and_write_only_caller_scratch() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let object = unsafe { native::module_accessor(1) };
    let local = native::Vector3 { x: 1., y: 2., z: 3. };
    let mut world = native::Vector3 { x: 0., y: 0., z: 0. };
    let before = READS.with(|r| r.borrow().len());
    unsafe {
        assert!(game_reader::queries::copied_attack_geometry(object, 0, false).is_none());
        game_reader::queries::joint_position(object, 1, &local, &mut world, true);
        assert!(game_reader::queries::cliff_position(object).x.is_nan());
    }
    assert!([world.x, world.y, world.z].iter().all(|v| v.is_nan()));
    assert_eq!(READS.with(|r| r.borrow().len()), before);
    assert_eq!(WORLD.with(|w| w.borrow()[0].damage), 10.);
}

#[test]
fn unavailable_joint_does_not_cancel_other_observations_on_a_valid_lease() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    let _lease = game_reader::reader::SampleLease::install(Some(sample));
    let object = unsafe { native::module_accessor(1) };
    let local = native::Vector3 { x: 1., y: 2., z: 3. };
    let mut world = native::Vector3 { x: 0., y: 0., z: 0. };
    ATTACK_MODE.with(|mode| mode.set(4));
    unsafe { game_reader::queries::joint_position(object, 9, &local, &mut world, true); }
    assert!(world.x.is_nan());
    assert!(game_reader::reader::complete());
    ATTACK_MODE.with(|mode| mode.set(1));
    unsafe { game_reader::queries::joint_position(object, 9, &local, &mut world, true); }
    assert_eq!(world.x, 1.);
}

#[test]
fn copied_geometry_and_world_transforms_share_exact_keys_only_within_callback() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    CAPTURE_ENABLED.with(|enabled| enabled.set(false));
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    let object = unsafe { native::module_accessor(1) };
    ATTACK_MODE.with(|mode| mode.set(1));
    for callback in 0..2 {
        let mut current = sample;
        current.generation += callback;
        current.update += callback;
        let _lease = game_reader::reader::SampleLease::install(Some(current));
        READS.with(|reads| reads.borrow_mut().clear());
        for _consumer in 0..3 {
            let data = unsafe { game_reader::queries::copied_attack_geometry(object, 0, false) }.unwrap();
            assert_eq!((data.node, data.size, data.power), (9, 2., 7.));
            let local = native::Vector3 { x: data.x, y: data.y, z: data.z };
            let mut world = native::Vector3 { x: 0., y: 0., z: 0. };
            unsafe { game_reader::queries::joint_position(object, data.node, &local, &mut world, true); }
            assert_eq!([world.x, world.y, world.z], [1., 2., 3.]);
        }
        assert_eq!(READS.with(|r| r.borrow().iter().filter(|&&name| name == "attack_geometry").count()), 1);
        assert_eq!(READS.with(|r| r.borrow().iter().filter(|&&name| name == "joint_position").count()), 1);
        for (slot, secondary, id) in [(1, false, 1), (0, true, 1), (0, false, 2)] {
            let other = unsafe { native::module_accessor(id) };
            assert!(unsafe { game_reader::queries::copied_attack_geometry(other, slot, secondary) }.is_some());
        }
        for (node, x, transform) in [(10, 1., true), (9, -0., true), (9, 0., true), (9, 1., false)] {
            let local = native::Vector3 { x, y: 2., z: 3. };
            let mut world = native::Vector3 { x: 0., y: 0., z: 0. };
            unsafe { game_reader::queries::joint_position(object, node, &local, &mut world, transform); }
        }
        assert_eq!(READS.with(|r| r.borrow().iter().filter(|&&name| name == "attack_geometry").count()), 4);
        assert_eq!(READS.with(|r| r.borrow().iter().filter(|&&name| name == "joint_position").count()), 5);
        assert!(game_reader::reader::complete());
    }
    {
        let _lease = game_reader::reader::SampleLease::install(Some(sample));
        assert!(unsafe { game_reader::queries::copied_attack_geometry(object, 0, false) }.is_some());
        WORLD.with(|world| world.borrow_mut()[0].active = false);
        READS.with(|reads| reads.borrow_mut().clear());
        assert!(unsafe { game_reader::queries::copied_attack_geometry(object, 0, false) }.is_none());
        assert!(READS.with(|reads| reads.borrow().is_empty()));
    }
    let _lease = game_reader::reader::SampleLease::install(None);
    READS.with(|reads| reads.borrow_mut().clear());
    assert!(unsafe { game_reader::queries::copied_attack_geometry(object, 0, false) }.is_none());
    assert!(READS.with(|reads| reads.borrow().is_empty()));
}

#[test]
fn copied_geometry_rejects_reentry_identity_loss_and_snapshot_phase_before_reuse() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    let object = unsafe { native::module_accessor(1) };
    for mode in [0, 1, 2, 3] {
        WORLD.with(|w| w.borrow_mut()[0].active = true);
        let _lease = game_reader::reader::SampleLease::install(Some(sample));
        ATTACK_MODE.with(|value| value.set(mode));
        let result = unsafe { game_reader::queries::copied_attack_geometry(object, 0, false) };
        assert_eq!(result.is_some(), mode == 1);
        let before = READS.with(|reads| reads.borrow().len());
        if mode == 0 {
            assert!(unsafe { game_reader::queries::copied_attack_geometry(object, 0, false) }.is_none());
            assert_eq!(READS.with(|reads| reads.borrow().len()), before);
        }
        if mode <= 1 {
            let phase = game_reader::queries::SnapshotOnlyLease::acquire();
            assert!(unsafe { game_reader::queries::copied_attack_geometry(object, 0, false) }.is_none());
            drop(phase);
        }
        assert!(unsafe { game_reader::queries::copied_attack_geometry(object, 0, false) }.is_none());
        assert_eq!(READS.with(|reads| reads.borrow().len()), before);
    }
}

fn copied_status_test_sample() -> game_reader::sampling::FighterSample {
    reset();
    read_fighter(1)
}

#[test]
fn copied_status_categories_cover_verified_ranges_without_native_reads() {
    use kirby_assist_core::fighters::native_states::status as s;
    let _guard = TEST_LOCK.lock().unwrap();
    let mut fighter = copied_status_test_sample();
    READS.with(|r| r.borrow_mut().clear());
    for current in (s::DAMAGE_SONG_START..=s::DAMAGE_SONG_END)
        .chain(s::DAMAGE_SLEEP_START..=s::SLEEP_END)
    {
        fighter.status = current;
        assert!(fighter.status_facts().sleeping, "sleep status {current:#x}");
    }
    for current in [s::DAMAGE_SONG_START - 1, s::DAMAGE_SONG_END + 1,
        s::DAMAGE_SLEEP_START - 1, s::SLEEP_END + 1]
    {
        fighter.status = current;
        assert!(!fighter.status_facts().sleeping);
    }
    for current in s::DOWN..=s::DOWN_REFLECT_LR {
        fighter.status = current;
        let facts = fighter.status_facts();
        assert!(facts.knockdown);
        assert_eq!(facts.getup, (s::DOWN_STAND..=s::DOWN_STAND_ATTACK).contains(&current));
    }
    for current in s::FURAFURA_STAND..=s::FURAFURA_END {
        fighter.status = current;
        assert!(fighter.status_facts().stunned);
        assert!(!fighter.status_facts().knockdown);
    }
    for current in [s::SHIELD_BREAK_FLY, s::SHIELD_BREAK_FALL, s::SHIELD_BREAK_DOWN,
        s::DAMAGE, s::DAMAGE_FLY]
    {
        fighter.status = current;
        let facts = fighter.status_facts();
        assert!(!facts.stunned && !facts.knockdown && !facts.getup);
    }
    for current in [s::BURY - 1, s::BURY, s::BURY + 1] {
        fighter.status = current;
        assert_eq!(fighter.status_facts().buried, current == s::BURY);
    }
    assert!(READS.with(|r| r.borrow().is_empty()));
}

#[test]
fn copied_recovery_and_special_facts_are_narrow_and_kind_specific() {
    use kirby_assist_core::fighters::{fighter_kinds as kind,
        native_states::{fighter_status as fs, status as s}};
    let _guard = TEST_LOCK.lock().unwrap();
    let mut fighter = copied_status_test_sample();
    READS.with(|r| r.borrow_mut().clear());
    for current in s::CLIFF_ATTACK..=s::CLIFF_JUMP3 {
        fighter.status = current;
        assert!(fighter.status_facts().ledge_recovery);
    }
    for current in [s::CLIFF_CATCH_MOVE, s::CLIFF_CATCH, s::CLIFF_WAIT, s::CLIFF_JUMP3 + 1] {
        fighter.status = current;
        assert!(!fighter.status_facts().ledge_recovery);
    }
    for current in [s::FALL_SPECIAL, s::LANDING_FALL_SPECIAL] {
        fighter.status = current;
        let facts = fighter.status_facts();
        assert_eq!(facts.special_fall, current == s::FALL_SPECIAL);
        assert!(!facts.special);
    }
    fighter.kind = -1;
    for current in s::SPECIAL_N..=s::SPECIAL_LW {
        fighter.status = current;
        let facts = fighter.status_facts();
        assert!(facts.special);
        assert_eq!(facts.up_special, current == s::SPECIAL_HI);
    }
    fighter.kind = kind::KIRBY;
    for current in [fs::KIRBY_SPECIAL_HI2, fs::KIRBY_SPECIAL_HI3, fs::KIRBY_SPECIAL_HI4] {
        fighter.status = current;
        let facts = fighter.status_facts();
        assert!(facts.special && facts.up_special);
        fighter.kind = -1;
        let facts = fighter.status_facts();
        assert!(!facts.special && !facts.up_special);
        fighter.kind = kind::KIRBY;
    }
    fighter.status = -1;
    fighter.previous_status = s::SPECIAL_HI;
    assert_eq!(fighter.status_facts(), game_reader::sampling::StatusFacts::default());
    assert!(READS.with(|r| r.borrow().is_empty()));
}

#[test]
fn native_readiness_is_copied_once_and_transitioning_state_cannot_authorize_input() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let fighter = read_fighter(1);
    assert!(fighter.additional.readiness.stable());
    let sample = game_reader::sampling::MatchSample {
        fighters: [Some(fighter); game_reader::sampling::CAPACITY],
        local: 1,
        generation: 1,
        update: 1,
        captured: Instant::now(),
        context: Default::default(), stage_id: Some(7),
        roster_ids: [None; game_reader::sampling::CAPACITY],
    };
    CAPTURE_ENABLED.with(|enabled| enabled.set(false));
    let _lease = game_reader::reader::SampleLease::install(Some(sample));
    READS.with(|reads| reads.borrow_mut().clear());
    for _ in 0..2 {
        let sample = game_reader::reader::current_fighter(1).unwrap();
        assert!(sample.additional.readiness.stable());
    }
    READS.with(|reads| assert!(!reads.borrow().contains(&"status_changing")));
    TRANSITIONING.with(|changing| changing.set(true));
    assert!(!unsafe { game_reader::reader::timing_matches(&fighter) });
    let changing = read_fighter(1);
    assert!(!changing.additional.readiness.stable());
    assert_eq!(changing.additional.readiness.next_status, Some(18));
    assert!(!game_reader::sampling::NativeReadiness::default().stable());
}

#[test]
fn baseline_captures_resources_contact_permissions_stocks_and_stage_without_repeat_reads() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    let fighter = sample.fighter(1, Instant::now()).unwrap();
    assert_eq!(sample.stage_id, Some(7));
    assert_eq!(fighter.stocks, Some(1));
    assert_eq!(fighter.additional.is_cpu, Some(false));
    assert_eq!(sample.context.slow_rate, 0.5);
    assert!(!sample.context.training);
    let shield = fighter.additional.shield.unwrap();
    assert_eq!((shield.current, shield.maximum), (40., 50.));
    let jumps = fighter.additional.jumps.unwrap();
    assert_eq!((jumps.used, jumps.maximum, jumps.remaining()), (1, 2, 1));
    assert_eq!(fighter.additional.ground_contact, [true, false, false, false]);
    assert_eq!(fighter.additional.hit_status, Some(0));
    let object = unsafe { native::module_accessor(1) };
    let _lease = game_reader::reader::SampleLease::install(Some(sample));
    let before = READS.with(|r| r.borrow().len());
    for _ in 0..8 {
        assert_eq!(unsafe { game_reader::reader::work_float(object, 0x6) }, 40.);
        assert_eq!(unsafe { game_reader::reader::work_float(object, 0x8) }, 50.);
        assert_eq!(unsafe { game_reader::reader::work_int(object, 0x10000002) }, 1);
        assert_eq!(unsafe { game_reader::queries::whole_hit_status(object, 0) }, 0);
        assert!(unsafe { game_reader::queries::ground_touch(object, 0x8) });
        for term in game_reader::sampling::OBSERVED_TRANSITIONS {
            assert!(unsafe { game_reader::queries::transition_enabled(object, term) });
        }
    }
    assert_eq!(READS.with(|r| r.borrow().len()), before);
    assert!(game_reader::reader::complete());
}

#[test]
fn reader_capture_survives_disconnected_transport() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    CAPTURE_ENABLED.with(|enabled| enabled.set(false));
    let mut controller = live::controller::Controller { connected: 1 };
    let wrapper = (&mut controller as *mut live::controller::Controller).cast();
    let sample = unsafe { sample_mapper(wrapper, 0) }.unwrap();
    assert_eq!(sample.fighter(1, Instant::now()).unwrap().stocks, Some(1));
    assert_eq!(sample.fighter(2, Instant::now()).unwrap().damage, 20.);
    assert!(sample.fighters.iter().flatten().all(|fighter|
        fighter.additional.surfaces[0].is_some()));
    READS.with(|reads| {
        let reads = reads.borrow();
        for name in ["ground_touch_position", "ground_touch_normal", "ground_touch_material"] {
            assert_eq!(reads.iter().filter(|read| **read == name).count(), 2);
        }
        assert_eq!(reads.iter().filter(|read| **read == "stock_count").count(), 2);
    });
    assert!(unsafe { game_reader::reader::capture_current(&sample, 0) });
    {
        let _lease = game_reader::reader::SampleLease::install(Some(sample));
        let fresh = unsafe { sample_mapper(wrapper, 0) }.unwrap();
        assert_ne!(fresh.identity(), sample.identity());
        assert_eq!(game_reader::reader::current().unwrap().identity(), sample.identity());
        assert!(!unsafe { game_reader::reader::capture_current(&sample, 0) });
    }
    assert!(sample.fighter(1, sample.captured + Duration::from_millis(36)).is_none());
    CAPTURE_ENABLED.with(|enabled| enabled.set(true));
    let next = unsafe { sample_mapper(wrapper, 0) }.unwrap();
    assert_eq!(next.generation, sample.generation);
    assert!(next.update > sample.update);
    READY.with(|ready| ready.set(false));
    assert!(unsafe { sample_mapper(wrapper, 0) }.is_none());
    assert!(game_reader::reader::packet_fence().is_none());
}

#[test]
fn object_capture_requires_demand_and_keeps_remembered_identities() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    CAPTURE_ENABLED.with(|enabled| enabled.set(false));
    let id = 0x10000001;
    WORLD.with(|world| world.borrow_mut().push(Box::new(native::Object {
        id, damage: 0., stopped: false, active: true, status: 0,
    })));
    unsafe { game_reader::objects::remember(native::module_accessor(id)); }
    READS.with(|reads| reads.borrow_mut().clear());
    assert!(READS.with(|reads| reads.borrow().is_empty()));
    let objects = collect_objects();
    assert_eq!(objects.iter().map(|object| object.id).collect::<Vec<_>>(), [id]);
    READS.with(|reads| {
        let reads = reads.borrow();
        assert_eq!(reads.iter().filter(|read| **read == "attack_active").count(), 8);
        assert_eq!(reads.len(), 19); // Includes final status, kind and owner validation.
    });
    game_reader::objects::clear();
    assert!(collect_objects().is_empty());
    unsafe { game_reader::objects::remember(native::module_accessor(id)); }
    WORLD.with(|world| world.borrow_mut().last_mut().unwrap().active = false);
    assert!(collect_objects().is_empty());
}

#[test]
fn surface_contact_is_available_without_recording() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    CAPTURE_ENABLED.with(|enabled| enabled.set(false));
    let fighter = read_fighter(1);
    assert_eq!(fighter.additional.ground_contact, [true, false, false, false]);
    assert!(fighter.additional.surfaces[0].is_some());
    READS.with(|reads| {
        let reads = reads.borrow();
        for name in ["ground_touch_position", "ground_touch_normal", "ground_touch_material"] {
            assert_eq!(reads.iter().filter(|read| **read == name).count(), 1);
        }
    });
    assert!(fighter.additional.surfaces[0].is_some());
    assert!(!CAPTURE_ENABLED.with(|enabled| enabled.get()));
}

#[test]
fn baseline_rejects_nonfinite_xy_before_native_dead_area_probe() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let fighter = read_fighter(1);
    assert_eq!(fighter.additional.battle.unwrap().dead_area, 1);
    assert_eq!(READS.with(|reads| reads.borrow().iter()
        .filter(|name| **name == "check_dead_area").count()), 1);
    for axis in 0..2 {
        for invalid in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut position = [1., 0.];
            position[axis] = invalid;
            POSITION_OVERRIDE.with(|override_position| override_position.set(Some(position)));
            READS.with(|reads| reads.borrow_mut().clear());
            assert!(!read_fighter(1).has_combat_state());
            assert!(!READS.with(|reads| reads.borrow().contains(&"check_dead_area")));
        }
    }
}

#[test]
fn invalid_resource_values_remain_unknown_and_cannot_trigger_native_fallback() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    INVALID_RESOURCES.with(|invalid| invalid.set(true));
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    let fighter = sample.fighter(1, Instant::now()).unwrap();
    assert!(fighter.additional.shield.is_none());
    assert!(fighter.additional.jumps.is_none());
    let object = unsafe { native::module_accessor(1) };
    let _lease = game_reader::reader::SampleLease::install(Some(sample));
    let before = READS.with(|r| r.borrow().len());
    assert!(unsafe { game_reader::reader::work_float(object, 0x6) }.is_nan());
    assert!(!game_reader::reader::complete());
    assert_eq!(READS.with(|r| r.borrow().len()), before);
}

#[test]
fn lifecycle_snapshots_keep_status_without_combat_reads_or_losing_opponents() {
    use kirby_assist_core::fighters::native_states::{status, situation};
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    for status in [status::DEAD, status::STANDBY, status::REBIRTH] {
        WORLD.with(|world| world.borrow_mut()[0].status = status);
        READS.with(|reads| reads.borrow_mut().clear());
        let fighter = read_fighter(1);
        assert_eq!(fighter.status, status);
        assert_eq!(fighter.situation, situation::UNAVAILABLE);
        assert_eq!(fighter.stocks, None);
        assert_eq!(fighter.additional.entry_id, Some(0));
        assert!(!READS.with(|reads| reads.borrow().contains(&"stock_count")));
        assert_eq!(fighter.transition(game_reader::sampling::FIRST_TERM), None);
        assert!(fighter.additional.shield.is_none());
        assert!(!READS.with(|reads| reads.borrow().contains(&"motion_frame")));
        let sample = unsafe { game_reader::reader::Reader::new().read(None) }.unwrap();
        assert_eq!(sample.fighters.iter().flatten().count(), 2);
        let recorded = sample.fighters[0].unwrap();
        assert_eq!(recorded.stocks, Some(1));
        assert_eq!(recorded.additional.is_cpu, Some(false));
    }
}

#[test]
fn dedicated_spectate_rejects_even_a_matching_route_but_preserves_recording() {
    use game_reader::scene::{ModeObservation, MODE};
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let wrapper = std::ptr::addr_of_mut!(controller).cast();
    let mut reader = game_reader::reader::Reader::new();
    let arena = ModeObservation { initialized: true, melee: 0, mode: 0x07010200 };
    MODE.set(Some(arena));
    assert!(unsafe { reader.read(Some(0)) }.is_some());
    MODE.set(Some(ModeObservation { mode: 0x07020000, ..arena }));
    READS.with_borrow_mut(Vec::clear);
    assert!(unsafe { sample_mapper(wrapper, 0) }.is_none());
    assert!(unsafe { reader.read(Some(0)) }.is_none());
    assert!(READS.with_borrow(|reads| !reads.contains(&"stage_id") && !reads.contains(&"motion_frame")));
    let recorded = unsafe { reader.read(None) }.unwrap();
    assert_eq!(recorded.fighters.iter().flatten().count(), 2);
    MODE.set(Some(arena));
    assert!(unsafe { sample_mapper(wrapper, 0) }.is_some());
}

#[test]
fn mapper_route_probe_rejects_scene_and_clock_drift_inside_a_fresh_lease() {
    use game_reader::{reader::*, scene::{ModeObservation, MODE}};
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    TICK.set(77);
    let mut reader = Reader::new();
    reader.tick = Some(77);
    let sample = unsafe { reader.read(Some(0)) }.unwrap();
    let _lease = SampleLease::install(Some(sample));
    let current = || unsafe { mapper_scene_current() };
    assert!(current());
    TICK.set(78);
    assert!(!current());
    TICK.set(77);
    READY.set(false);
    assert!(!current());
    READY.set(true);
    STAGE.set(8);
    assert!(!current());
    STAGE.set(7);
    TRAINING.set(true);
    assert!(!current());
    TRAINING.set(false);
    MODE.set(Some(ModeObservation { initialized: true, melee: 0, mode: 0x07010200 }));
    assert!(!current());
    MODE.set(None);
    assert!(current());
}

#[test]
fn spectator_rounds_skip_stage_and_combat_reads_then_reacquire_local_play() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let wrapper = (&mut controller as *mut live::controller::Controller).cast();
    let first = unsafe { sample_mapper(wrapper, 0) }.unwrap();
    WORLD.with(|world| world.borrow_mut()[0].active = false);
    for _ in 0..3 {
        READY.set(false);
        assert!(unsafe { sample_mapper(wrapper, 0) }.is_none());
        READY.set(true);
        READS.with(|reads| reads.borrow_mut().clear());
        for _ in 0..600 {
            assert!(unsafe { sample_mapper(wrapper, 0) }.is_none());
        }
        assert!(game_reader::reader::latest().is_none());
        assert!(game_reader::reader::packet_fence().is_none());
        READS.with(|reads| {
            let reads = reads.borrow();
            assert!(!reads.contains(&"stage_id") && !reads.contains(&"motion_frame"));
        });
    }
    WORLD.with(|world| world.borrow_mut()[0].active = true);
    let next = unsafe { sample_mapper(wrapper, 0) }.unwrap();
    assert_ne!(first.generation, next.generation);
    assert_eq!(next.local, 1);
}

#[test]
fn local_death_and_rebirth_reject_samples_but_respawn_reacquires_same_match() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let wrapper = (&mut controller as *mut live::controller::Controller).cast();
    let first = unsafe { sample_mapper(wrapper, 0) }.unwrap();
    for status in [kirby_assist_core::fighters::native_states::status::DEAD,
        kirby_assist_core::fighters::native_states::status::REBIRTH] {
        WORLD.with(|world| world.borrow_mut()[0].status = status);
        assert!(unsafe { sample_mapper(wrapper, 0) }.is_none());
        assert!(game_reader::reader::latest().is_none());
    }
    WORLD.with(|world| world.borrow_mut()[0].status = 0);
    let respawn = unsafe { sample_mapper(wrapper, 0) }.unwrap();
    assert_eq!(respawn.generation, first.generation);
    assert!(respawn.update > first.update);
    assert_eq!(respawn.local, 1);
    assert_eq!(respawn.fighters.iter().flatten().count(), 2);
}

#[test]
fn consecutive_capture_rejects_out_of_play_local_without_opponent_reads() {
    use kirby_assist_core::fighters::native_states::status;
    let _guard = TEST_LOCK.lock().unwrap();
    CAPTURE_ENABLED.with(|enabled| enabled.set(false));
    for status in [status::DEAD, status::REBIRTH, status::STANDBY, status::ENTRY, status::LOSE] {
        reset();
        let mut controller = live::controller::Controller { connected: 1 };
        let wrapper = (&mut controller as *mut live::controller::Controller).cast();
        let first = unsafe { sample_mapper(wrapper, 0) }.unwrap();
        WORLD.with(|world| world.borrow_mut()[0].status = status);
        READS.with(|reads| reads.borrow_mut().clear());
        assert!(unsafe { sample_mapper(wrapper, 0) }.is_none());
        READS.with(|reads| {
            let reads = reads.borrow();
            let expected_status_reads = 2;
            assert_eq!(reads.iter().filter(|&&read| read == "status_kind").count(), expected_status_reads);
            assert!(!reads.contains(&"damage_percent"));
        });
        assert!(game_reader::reader::packet_fence().is_none());
        WORLD.with(|world| world.borrow_mut()[0].status = 0);
        let next = unsafe { sample_mapper(wrapper, 0) }.unwrap();
        assert_eq!(next.generation, first.generation);
        assert!(next.update > first.update);
    }
}

#[test]
fn disabled_recording_skips_capture_and_nonfinite_queries_are_unavailable_only() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    let object = unsafe { native::module_accessor(1) };
    CAPTURE_ENABLED.with(|enabled| enabled.set(false));
    {
        let _lease = game_reader::reader::SampleLease::install(Some(sample));
        assert_eq!(unsafe { game_reader::queries::param_float(object, 10, 2) }, 12.);
        game_reader::queries::observations(|_, _| panic!("disabled capture invoked receiver"));
    }
    CAPTURE_ENABLED.with(|enabled| enabled.set(true));
    let _lease = game_reader::reader::SampleLease::install(Some(sample));
    assert_eq!(unsafe { game_reader::queries::param_float(object, 10, 3) }, 13.);
    game_reader::queries::observations(|queries, coverage| {
        assert_eq!(queries.len(), 1);
        assert_eq!(coverage.controller_dropped, 0);
    });
}


#[test]
fn existing_geometry_reads_are_deduplicated_bounded_and_reset_per_lease() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    CAPTURE_ENABLED.with(|enabled| enabled.set(true));
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    let object = unsafe { native::module_accessor(1) };
    {
        let _lease = game_reader::reader::SampleLease::install(Some(sample));
        unsafe {
            game_reader::queries::cliff_position(object);
            game_reader::queries::cliff_position(object);
            game_reader::queries::copied_attack_geometry(object, 0, false);
            let local = native::Vector3 { x: 1., y: 2., z: 3. };
            let mut world = native::Vector3 { x: 0., y: 0., z: 0. };
            for joint in 0..260 {
                game_reader::queries::joint_position(object, joint, &local, &mut world, true);
            }
        }
        game_reader::capture_geometry();
        CAPTURED_GEOMETRY.with(|g| {
            let (details, coverage) = &*g.borrow();
            assert_eq!(details.len(), 262);
            assert_eq!(coverage.deduplicated, 1);
            assert_eq!(coverage.dropped, 0);
            assert_eq!(coverage.unavailable, 1);
            assert_eq!(details[0].kind, 3);
            assert_eq!(&details[0].floats[..3], &[1., 2., 3.]);
            assert_eq!(details[1].availability, 2);
            assert!(details.iter().all(|d| d.update == sample.update && d.object == 1));
        });
    }
    let _lease = game_reader::reader::SampleLease::install(Some(sample));
    game_reader::capture_geometry();
    CAPTURED_GEOMETRY.with(|g| {
        assert!(g.borrow().0.is_empty());
        assert_eq!(g.borrow().1.dropped, 0);
    });
}

#[test]
fn recording_only_disconnect_and_post_delivery_details() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    CAPTURE_ENABLED.with(|enabled| enabled.set(true));
    let mut controller = live::controller::Controller { connected: 0 };
    let wrapper = (&mut controller as *mut live::controller::Controller).cast();
    assert!(unsafe { sample_mapper(wrapper, 0) }.is_none());
    assert!(game_reader::reader::packet_fence().is_none());
    controller.connected = 1;
    assert_eq!(controller.connected, 1);
    let mut sample = unsafe { sample_mapper(wrapper, 0) }.unwrap();
    // Exercise a round previously skipped by the match context sampler.
    sample.update = 5;
    assert_eq!(sample.fighter(2, sample.captured).unwrap().stocks, Some(2));
    let _lease = game_reader::reader::SampleLease::install(Some(sample));
    unsafe { game_reader::queries::capture_recording_details(&sample); }
    use game_reader::recording::Query;
    game_reader::queries::observations(|queries, coverage| {
        assert_eq!(coverage.query_dropped, 0);
        assert_eq!(coverage.scope, 1 | 4);
        for id in [1, 2] {
            let count = |key: Query| queries.iter().filter(|q| q.object == id && q.query == key as u16).count();
            assert_eq!(count(Query::TransitionMask), 3);
            let words: Vec<_> = queries.iter().filter(|q| q.object == id && q.query == Query::TransitionMask as u16)
                .map(|q| (q.args[0], q.args[1], q.value)).collect();
            assert_eq!(words, [(0x1e000000, 64, u64::MAX), (0x1e000040, 64, u64::MAX),
                (0x1e000080, 39, (1 << 39) - 1)]);
            assert_eq!(count(Query::EffectiveButtonOn), 18);
            for key in [Query::FighterSlowRate, Query::DamageReaction, Query::ComboCount,
                Query::TouchFlags, Query::PreviousPositionX, Query::StatusChanging,
                Query::HoldingItem, Query::UnclampedStickX, Query::LandingFrame] {
                assert_eq!(count(key), 1);
            }
            assert_eq!(count(Query::DamageVectorStickX), usize::from(id == 2));
            assert_eq!(count(Query::DamageAttackLockout), usize::from(id == 2));
            assert_eq!(count(Query::AerialLandingEnabled), 0);
            assert_eq!(count(Query::HeldItemId), 0);
            assert_eq!(count(Query::ShieldActive), 1);
            assert_eq!(count(Query::DefenseTeam), 1);
            assert_eq!(count(Query::ContactLatched), 7);
            assert_eq!(count(Query::SearchActive), 0);
            assert!(queries.iter().any(|q| q.object == id && q.query == Query::ContactLatched as u16
                && q.args == [4, 0, 0, 0, 0] && q.value == 1));
            assert_eq!(count(Query::ReflectorActive), 0);
            assert_eq!(count(Query::AbsorberActive), 0);
            assert_eq!(count(Query::InputPreviousButtons), 1);
            assert!(queries.iter().any(|q| q.object == id && q.query == Query::InputPreviousButtons as u16
                && q.value == u64::MAX));
            assert_eq!(count(Query::KirbyCopyKind), 1);
            assert_eq!(count(Query::CloudLimitGauge), 0);
            assert_eq!(count(Query::EnergyEnabled), 11);
            assert_eq!(count(Query::EnergySuspended), 11);
            assert_eq!(count(Query::EnergySpeedX), 5);
            assert_eq!(count(Query::EffectiveStickX), 1);
            assert_eq!(count(Query::EffectiveStickY), 1);
            let flags: Vec<_> = queries.iter()
                .filter(|q| q.object == id && q.query == Query::EffectiveCommandFlags as u16)
                .map(|q| (q.args[0], q.value))
                .collect();
            assert_eq!(flags, [(0, 0), (1, 1), (2, 2), (3, i32::MIN as u64)]);
            for timer in [0x10000051, 0x10000004, 0x10000092, 0x10000093, 0x1000009A, 0x10000079] {
                assert!(queries.iter().any(|q| q.object == id && q.query == Query::WorkInt as u16
                    && q.args[0] == timer && q.update == sample.update));
            }
        }
        for key in [Query::SlowRate, Query::TrainingMode, Query::WorldMoveSeed, Query::ManagerEntryCount] {
            assert!(queries.iter().any(|q| q.query == key as u16 && q.update == sample.update));
        }
        for key in [Query::ReservedLaunchX, Query::ReservedLaunchY, Query::AttackerEntry] {
            assert!(queries.iter().any(|q| q.object == 2 && q.query == key as u16));
        }
    });
    let reads = || READS.with(|r| r.borrow().iter().filter(|&&name| name == "ray_check").count());
    let before = reads();
    assert!(before > 0);
    unsafe { game_reader::queries::capture_recording_details(&sample); }
    assert_eq!(reads(), before);
}

#[test]
fn reader_preserves_expired_recovery_and_rejects_countdown_drift_on_a_frozen_pose() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let frozen = read_fighter(2);
    assert_eq!(frozen.reaction, Some(12.));
    REACTION_FRAMES.with(|frames| frames.set(9.));
    assert!(!unsafe { game_reader::reader::timing_matches(&frozen) });
    for (remaining, expected) in [(9., Some(9.)), (-1., Some(-1.)), (-20., None), (f32::NAN, None)] {
        REACTION_FRAMES.with(|frames| frames.set(remaining));
        let sample = read_fighter(2);
        assert_eq!(sample.reaction, expected);
    }
}

#[test]
fn recorder_rejects_motion_and_hitstop_drift_independently() {
    use game_reader::reader::timing_matches;
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut moving = read_fighter(1);
    let mut frozen = read_fighter(2);
    unsafe {
        assert!(timing_matches(&moving));
        assert!(timing_matches(&frozen));
        moving.rate = 0.5;
        assert!(!timing_matches(&moving));
        moving.rate = 1.;
        moving.frame += 1.;
        assert!(!timing_matches(&moving));
        assert!(timing_matches(&frozen));
        frozen.hitstop = Some(2);
        assert!(!timing_matches(&frozen));
        frozen.hitstop = Some(3);
        WORLD.with(|world| world.borrow_mut()[1].stopped = false);
        assert!(!timing_matches(&frozen));
    }
}

#[test]
fn recorder_and_assist_share_fighter_reads_with_and_without_a_verified_tick() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    for tick in [None, Some(77)] {
        let mut reader = game_reader::reader::Reader::new();
        reader.tick = tick;
        let base = unsafe { reader.read(None) }.unwrap();
        READS.with(|reads| reads.borrow_mut().clear());
        let mut controller = live::controller::Controller { connected: 1 };
        let wrapper = (&mut controller as *mut live::controller::Controller).cast();
        let local = unsafe { game_reader::reader::sample_mapper(wrapper, 0, &mut reader) }.unwrap();
        assert_eq!(local.captured, base.captured);
        assert_eq!(local.local, 1);
        assert_ne!(local.update, base.update);
        assert_eq!(local.fighters[1].unwrap().damage, base.fighters[1].unwrap().damage);
        assert!(!READS.with(|r| r.borrow().contains(&"attack_active")));
        WORLD.with(|w| w.borrow_mut()[1].stopped = !base.fighters[1].unwrap().stopped);
        let changed = unsafe { reader.read(Some(0)) }.unwrap();
        assert!(changed.fighters[1].is_none());
        let mut retry = game_reader::reader::Reader::new();
        retry.tick = tick;
        let fresh = unsafe { retry.read(Some(0)) }.unwrap();
        assert_ne!(fresh.fighters[1].unwrap().stopped, base.fighters[1].unwrap().stopped);
    }
}

#[test]
fn training_change_revokes_mapper_capture_and_same_tick_reuse() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut reader = game_reader::reader::Reader::new();
    reader.tick = Some(77);
    let mut controller = live::controller::Controller { connected: 1 };
    let wrapper = (&mut controller as *mut live::controller::Controller).cast();
    let sample = unsafe { game_reader::reader::sample_mapper(wrapper, 0, &mut reader) }.unwrap();
    assert!(unsafe { game_reader::reader::capture_current(&sample, 0) });
    TRAINING.set(true);
    assert!(!unsafe { game_reader::reader::capture_current(&sample, 0) });
    let recorded = unsafe { reader.read(None) }.unwrap();
    assert!(recorded.context.training);
}

#[test]
fn mapper_changes_generation_on_scene_replacement_even_after_a_missing_sample() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut pad = live::controller::Controller { connected: 1 };
    let wrapper = std::ptr::addr_of_mut!(pad).cast();
    let poll = || unsafe { sample_mapper(wrapper, 0) };
    let first = poll().unwrap();
    TRAINING.set(true);
    let training = poll().unwrap();
    assert_ne!(training.generation, first.generation);
    assert_eq!(poll().unwrap().generation, training.generation);
    STAGE.set(-1);
    assert!(poll().is_none());
    STAGE.set(8);
    let next = poll().unwrap();
    assert_ne!(next.generation, training.generation);
    assert_eq!(poll().unwrap().generation, next.generation);
}

#[test]
fn frozen_pose_cannot_reuse_a_changed_capture_link() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let sample = || {
        let mut reader = game_reader::reader::Reader::new();
        reader.tick = Some(77);
        unsafe { reader.read(Some(0)) }.unwrap().fighters[0].unwrap()
    };
    assert!(sample().capture);
    LINKED.set(false);
    assert!(!sample().capture);
    LINKED.set(true);
    assert!(sample().capture);
}

#[test]
fn later_callbacks_reuse_only_a_verified_current_tick() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let read = |tick, index| {
        let mut reader = game_reader::reader::Reader::new();
        reader.tick = tick;
        READS.with(|r| r.borrow_mut().clear());
        let sample = unsafe { reader.read(index) };
        // Damage is revalidated on a frozen pose. Surface collection only runs on a fresh read.
        let count = READS.with(|r| r.borrow().iter().filter(|&&name| name == "ground_touch_position").count());
        (sample, count)
    };
    let (_, first) = read(Some(77), Some(0));
    assert_eq!(first, 2);
    let transitions = || READS.with(|r| r.borrow().iter().filter(|&&name| name == "transition_enabled").count());
    assert_eq!(transitions(), 2 * sampling::OBSERVED_TRANSITIONS.len());
    let (recorded, repeated) = read(Some(77), None);
    assert_eq!(repeated, 0);
    assert_eq!(transitions(), 2 * sampling::OBSERVED_TRANSITIONS.len(), "refresh permissions on a reused pose");
    assert_eq!(recorded.unwrap().local, game_reader::recording::NO_LOCAL_FIGHTER);
    INVALID_RESOURCES.set(true);
    let (changed, refreshed) = read(Some(77), None);
    assert_eq!(refreshed, 2);
    assert!(changed.unwrap().fighters[0].unwrap().additional.shield.is_none());
    INVALID_RESOURCES.set(false);
    assert_eq!(read(Some(77), None).1, 2);
    WORLD.with(|world| world.borrow_mut()[0].stopped = true);
    let (changed, refreshed) = read(Some(77), Some(0));
    assert_eq!(refreshed, 2);
    assert!(changed.unwrap().fighters[0].unwrap().stopped);
    assert!(read(Some(78), None).0.is_none()); // Native counter remained at 77.
    assert_eq!(read(None, Some(0)).1, 2);
    assert_eq!(read(None, None).1, 2);
    READY.set(false);
    assert!(read(Some(77), None).0.is_none());
    READY.set(true);
    assert_eq!(read(Some(77), None).1, 2);
}

#[test]
fn assistance_reuses_exact_battle_fields_but_not_other_slots_or_masks() {
    use game_reader::queries as q;
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    CAPTURE_ENABLED.with(|enabled| enabled.set(false));
    let mut controller = live::controller::Controller { connected: 1 };
    let wrapper = (&mut controller as *mut live::controller::Controller).cast();
    let sample = unsafe { sample_mapper(wrapper, 0) }.unwrap();
    let f = sample.fighters[0].unwrap();
    let battle = f.additional.battle.unwrap();
    let _lease = game_reader::reader::SampleLease::install(Some(sample));
    let object = unsafe { native::module_accessor(f.id) };
    unsafe {
        assert_eq!(q::cancel_enabled(object), battle.cancel_enabled);
        assert_eq!(q::passable_ground(object), battle.passable_ground);
        assert_eq!(q::is_link(object, 2), f.capture_links[1]);
        assert_eq!(q::attack_infliction_now(object, native::COLLISION_KIND_MASK_HIT), battle.infliction_hit);
        for slot in 0..8 {
            assert_eq!(q::attack_active(object, slot, false), battle.active_attacks & (1 << slot) != 0);
        }
        let before = READS.with(|r| r.borrow().len());
        q::attack_active(object, 0, true);
        q::attack_infliction_now(object, 4);
        assert_eq!(READS.with(|r| r.borrow().len()), before + 2);
    }
    CAPTURE_ENABLED.with(|enabled| enabled.set(true));
}

#[test]
fn recorder_objects_preserve_owner_and_reject_ownership_drift() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let id = 0x40000001;
    WORLD.with(|world| world.borrow_mut().push(Box::new(native::Object {
        id, damage: 0., stopped: false, active: true, status: 42,
    })));
    unsafe { game_reader::objects::remember(native::module_accessor(id)); }
    let copied = collect_objects().into_iter().next().unwrap();
    assert_eq!(copied.owner, u64::from(id));
    assert_eq!(copied.status, 42);
    assert_eq!(copied.position, [id as f32, 0., 0.]);
    OWNER_READS.with(|reads| reads.set(0));
    OWNER_DRIFT.with(|drift| drift.set(true));
    let changed = collect_objects();
    OWNER_DRIFT.with(|drift| drift.set(false));
    assert!(changed.is_empty());
}

#[test]
fn recorder_baseline_copies_supported_fighter_facts_without_policy_dependency() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let fighter = read_fighter(1);
    assert_eq!((fighter.id, fighter.status, fighter.situation), (1, 0, 0));
    assert_eq!((fighter.motion, fighter.frame, fighter.rate), (123, 2., 1.));
    assert_eq!(fighter.position, [1., 0.]);
    assert_eq!(fighter.damage, 10.);
    assert_eq!(fighter.capture, fighter.capture_links.into_iter().any(|link| link));
    assert!(fighter.additional.transitions.into_iter().all(|enabled| enabled));
    let battle = fighter.additional.battle.unwrap();
    assert_eq!((battle.entry_id, battle.position_z, battle.scale, battle.motion_end), (0, 0., 1., 30.));
    assert!(battle.cancel_enabled);
    assert!(!battle.passable_ground);
    assert_eq!(battle.dead_area, 1);
    let surface = fighter.additional.surfaces[0].unwrap();
    assert_eq!((surface.position, surface.normal, surface.material), ([1., 2.], [0., 1.], 7));
    assert!(fighter.additional.surfaces[1..].iter().all(Option::is_none));
    assert!(unsafe { game_reader::reader::timing_matches(&fighter) });
}

#[test]
fn recorder_details_cover_larger_rosters_without_losing_base_fighters() {
    use game_reader::recording::{self, Query};
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    WORLD.with(|world| {
        for id in 3..=5 {
            world.borrow_mut().push(Box::new(native::Object {
                id, damage: id as f32, stopped: false, active: true, status: 0,
            }));
        }
    });
    let mut controller = live::controller::Controller { connected: 1 };
    let mut sample = unsafe {
        sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0)
    }.unwrap();
    assert_eq!(sample.fighters.iter().flatten().count(), 5);
    let mut visited = Vec::new();
    let mut buffer = Vec::new();
    for batch in 0..3 {
        sample.update = 1 + batch;
        sample.captured = Instant::now();
        let _lease = game_reader::reader::SampleLease::install(Some(sample));
        unsafe { game_reader::queries::capture_recording_details(&sample); }
        game_reader::queries::observations(|queries, coverage| {
            let ids: Vec<_> = queries.iter().filter(|query| query.query == Query::EffectiveStickX as u16)
                .map(|query| query.object).collect();
            assert_eq!(ids, vec![1, 2, 3, 4, 5]);
            assert_eq!(coverage.query_dropped, 0);
            assert_eq!(coverage.scope & 4, 4);
            assert!(queries.iter().all(|query| query.update == sample.update));
            // Send the actual observation slice through the production wire validator.
            recording::encode(&mut buffer, &sample, batch as u32, false, &[],
                recording::Details { queries, coverage, ..Default::default() }).unwrap();
            visited.extend(ids);
        });
        assert_eq!(sample.fighters.iter().flatten().count(), 5);
    }
    assert_eq!(visited, [1, 2, 3, 4, 5].repeat(3));
}

#[test]
fn recording_situations_do_not_expand_assistance_admission() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    for situation in [3, 4, 6, 5, 7, 8, -1] {
        SITUATION.set(situation);
        let mut reader = game_reader::reader::Reader::new();
        let sample = unsafe { reader.read(None) }.unwrap();
        for fighter in sample.fighters.iter().flatten() {
            assert_eq!(fighter.additional.native_situation, (3..=7).contains(&situation).then_some(situation));
            assert_eq!(fighter.has_recording_pose(), matches!(situation, 3 | 4 | 6));
            assert!(!fighter.has_combat_state());
            assert_eq!(fighter.stocks, Some(fighter.id as u64));
        }
        assert!(unsafe { reader.read(Some(0)) }.is_none());
    }
}

#[test]
fn frozen_pose_rejects_damage_position_and_input_drift() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut fighter = read_fighter(2);
    let valid = |f: &game_reader::sampling::FighterSample| unsafe { game_reader::reader::timing_matches(f) };
    assert!(valid(&fighter));
    fighter.damage += 1.;
    assert!(!valid(&fighter));
    fighter.damage -= 1.;
    fighter.position[0] += 1.;
    assert!(!valid(&fighter));
    fighter.position[0] -= 1.;
    fighter.additional.inputs.as_mut().unwrap().buttons ^= 1;
    assert!(!valid(&fighter));
    fighter.additional.inputs.as_mut().unwrap().buttons ^= 1;
    fighter.additional.inputs.as_mut().unwrap().stick[1] = 0.;
    assert!(!valid(&fighter));
}

#[test]
fn status_slots_and_held_items_are_scoped_to_the_current_fighter() {
    use game_reader::recording::Query;
    use kirby_assist_core::fighters::native_states::status;
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    CAPTURE_ENABLED.set(true);
    let mut controller = live::controller::Controller { connected: 1 };
    let wrapper = (&mut controller as *mut live::controller::Controller).cast();
    WORLD.with(|w| {
        let mut actors = w.borrow_mut();
        actors[0].status = status::ATTACK_AIR;
        actors[1].status = status::GUARD_DAMAGE;
    });
    let sample = unsafe { sample_mapper(wrapper, 0) }.unwrap();
    WORLD.with(|w| w.borrow_mut().push(Box::new(native::Object {
        id: 0x40000001, damage: 0., stopped: false, active: true, status: 1,
    })));
    for item in [0x40000001, 0x40000002, 0x10000001, u64::MAX] {
        ITEM.set(item);
        let _lease = game_reader::reader::SampleLease::install(Some(sample));
        unsafe { game_reader::queries::capture_recording_details(&sample); }
        game_reader::queries::observations(|queries, coverage| {
            let value = |id, key: Query| queries.iter().find(|q| q.object == id && q.query == key as u16).map(|q| q.value);
            assert_eq!(value(1, Query::AerialLandingEnabled), Some(1));
            assert_eq!(value(2, Query::AerialLandingEnabled), None);
            assert_eq!(value(1, Query::ShieldImpactObject), None);
            assert_eq!(value(2, Query::ShieldImpactObject), Some(4));
            assert_eq!(value(1, Query::HeldItemId), (item == 0x40000001).then_some(item));
            assert_eq!(value(2, Query::HeldItemId), None);
            assert_eq!(coverage.query_dropped, 0);
        });
    }
}

#[test]
fn first_fighter_status_change_preserves_the_second_fighters_details() {
    use game_reader::recording::Query;
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    CAPTURE_ENABLED.set(true);
    let mut controller = live::controller::Controller { connected: 1 };
    let wrapper = (&mut controller as *mut live::controller::Controller).cast();
    let sample = unsafe { sample_mapper(wrapper, 0) }.unwrap();
    let _lease = game_reader::reader::SampleLease::install(Some(sample));
    WORLD.with(|w| w.borrow_mut()[0].status = kirby_assist_core::fighters::native_states::status::DEAD);
    unsafe { game_reader::queries::capture_recording_details(&sample); }
    game_reader::queries::observations(|queries, coverage| {
        let observed = |id, key: Query| queries.iter().any(|q| q.object == id && q.query == key as u16);
        assert!(!observed(1, Query::DamageReaction));
        assert!(observed(2, Query::DamageReaction));
        assert!(observed(2, Query::DamageVectorStickX));
        assert!(coverage.unavailable_queries > 0);
    });
}

#[test]
fn changing_status_does_not_reinterpret_overlapping_work_slots() {
    use game_reader::recording::Query;
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    CAPTURE_ENABLED.set(true);
    TRANSITIONING.set(true);
    let mut controller = live::controller::Controller { connected: 1 };
    let wrapper = (&mut controller as *mut live::controller::Controller).cast();
    let sample = unsafe { sample_mapper(wrapper, 0) }.unwrap();
    let _lease = game_reader::reader::SampleLease::install(Some(sample));
    unsafe { game_reader::queries::capture_recording_details(&sample); }
    game_reader::queries::observations(|queries, _| {
        let observed = |key: Query| queries.iter().any(|q| q.object == 2 && q.query == key as u16);
        assert!(observed(Query::NextStatusKind));
        assert!(observed(Query::ReservedLaunchX));
        assert!(observed(Query::KirbyCopyKind));
        assert!(!observed(Query::DamageVectorStickX));
        assert!(!observed(Query::DiveReserved));
    });
    let fighter = sample.fighters.iter().flatten().find(|f| f.id == 2).unwrap();
    NEXT_STATUS.set(19);
    assert!(!unsafe { game_reader::reader::timing_matches(fighter) });
    drop(_lease);
    NEXT_STATUS.set(-1);
    let unknown = unsafe { sample_mapper(wrapper, 0) }.unwrap();
    let _lease = game_reader::reader::SampleLease::install(Some(unknown));
    unsafe { game_reader::queries::capture_recording_details(&unknown); }
    game_reader::queries::observations(|queries, coverage| {
        assert!(coverage.unavailable_queries > 0);
        assert!(!queries.iter().any(|q| q.query == Query::NextStatusKind as u16));
        assert!(!queries.iter().any(|q| q.query == Query::DiveReserved as u16));
    });
    drop(_lease);
    TRANSITIONING.set(false);
    let settled = unsafe { sample_mapper(wrapper, 0) }.unwrap();
    let _lease = game_reader::reader::SampleLease::install(Some(settled));
    unsafe { game_reader::queries::capture_recording_details(&settled); }
    game_reader::queries::observations(|queries, _| {
        let observed = |key: Query| queries.iter().any(|q| q.object == 2 && q.query == key as u16);
        assert!(observed(Query::DiveReserved));
        assert!(observed(Query::DamageVectorStickX));
        assert!(!observed(Query::NextStatusKind));
    });
}
