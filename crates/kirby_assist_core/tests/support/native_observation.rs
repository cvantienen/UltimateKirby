// Expand in each host binary so native worlds and adapter globals remain isolated.
macro_rules! observation_status_reads {
    () => {
    pub unsafe fn status_kind(o: *mut Object) -> i32 {
        actor(o).status
    }
    pub unsafe fn status_changing(o: *mut Object) -> bool {
        actor(o).changing_status
    }
    pub unsafe fn situation_kind(o: *mut Object) -> i32 {
        actor(o).situation
    }
    pub unsafe fn is_stop(o: *mut Object) -> bool {
        actor(o).stopped
    }
    pub unsafe fn is_damage_stop(o: *mut Object) -> bool {
        actor(o).stopped
    }
    pub unsafe fn hitstop_remaining(o: *mut Object) -> u64 {
        actor(o).remaining_stop
    }
    pub unsafe fn facing(_: *mut Object) -> f32 {
        1.0
    }
    pub unsafe fn pos_x(o: *mut Object) -> f32 {
        actor(o).position[0]
    }
    pub unsafe fn pos_y(o: *mut Object) -> f32 {
        actor(o).position[1]
    }
    pub unsafe fn pos_z(o: *mut Object) -> f32 {
        actor(o).position[2]
    }
    pub unsafe fn speed_x(o: *mut Object, _: i32) -> f32 {
        actor(o).velocity[0]
    }
    pub unsafe fn speed_y(o: *mut Object, _: i32) -> f32 {
        actor(o).velocity[1]
    }
    pub unsafe fn team(o: *mut Object) -> u64 {
        u64::from(actor(o).id != 1)
    }
    pub unsafe fn attack_infliction_now(o: *mut Object, mask: i32) -> bool {
        assert_eq!(mask, COLLISION_KIND_MASK_HIT);
        actor(o).hit_now
    }
    pub unsafe fn contact_latched(o: *mut Object, mask: i32) -> bool {
        assert_eq!(mask, COLLISION_KIND_MASK_HIT);
        actor(o).hit_latched
    }
    pub unsafe fn work_int(o: *mut Object, key: i32) -> i32 {
        use kirby_assist_core::fighters::native_states::work_ids as w;
        match key {
            w::DODGE_XLU_FRAME => actor(o).dodge_clocks[0],
            w::DODGE_NORMAL_FRAME => actor(o).dodge_clocks[1],
            w::FIGHTER_INSTANCE_WORK_ID_INT_SUCCEED_ATTACKER_ENTRY_ID => actor(o).attacker_entry,
            w::FIGHTER_STATUS_GUARD_DAMAGE_WORK_INT_STIFF_FRAME => actor(o).reaction as i32,
            _ => panic!("unexpected native work integer {key:#x}"),
        }
    }
    };
}

macro_rules! observation_identity_reads {
    () => {
    pub unsafe fn previous_status(o: *mut Object, index: u32) -> i32 {
        assert_eq!(index, 0);
        actor(o).previous_status
    }
    pub unsafe fn fighter_kind(id: u32) -> i32 {
        let object = module_accessor(id);
        if object.is_null() {
            kirby_assist_core::fighters::fighter_kinds::KIRBY
        } else {
            actor(object).kind
        }
    }
    pub unsafe fn link_node_object_id(o: *mut Object, slot: i32) -> u64 {
        assert_eq!(slot, 0);
        actor(o).captor
    }
    pub unsafe fn is_active(id: u32) -> bool {
        !module_accessor(id).is_null()
    }
    };
}

macro_rules! observation_control_reads {
    () => {
    pub unsafe fn joint_position(
        o: *mut Object,
        _: u64,
        p: *const Vector3,
        out: *mut Vector3,
        _: bool,
    ) {
        let a = actor(o);
        *out = Vector3 {
            x: a.position[0] + (*p).x,
            y: a.position[1] + (*p).y,
            z: a.position[2] + (*p).z,
        };
    }
    pub unsafe fn get_stick_x(_: *mut Object) -> f32 { 0. }
    pub unsafe fn get_stick_y(_: *mut Object) -> f32 { 0. }
    pub unsafe fn game_command_flags(_: *mut Object, _: i32) -> i32 { 0 }
    pub unsafe fn check_button_on(o: *mut Object, button: i32) -> bool {
        assert!(matches!(button, 0x3 | 0x10));
        actor(o).guard & (1 << button) != 0
    }
    pub unsafe fn is_flag(o: *mut Object, _: i32) -> bool {
        actor(o).passive_disabled
    }
    pub unsafe fn transition_enabled(o: *mut Object, term: i32) -> bool {
        use kirby_assist_core::fighters::native_states::transition_terms as t;
        match term {
            t::CONT_ESCAPE_AIR => actor(o).air_escape,
            t::CONT_GUARD_ON => actor(o).guard_enabled,
            t::CONT_SPECIAL_LW => actor(o).special_enabled,
            t::PASSIVE | t::PASSIVE_FB => actor(o).floor_enabled,
            _ => false,
        }
    }
    pub unsafe fn param_float(_: *mut Object, key: u64, field: u64) -> f32 {
        if key == 0x6e5ec7051 {
            return match field {
                0xcf44ba9e5 => 0.3,
                0xc60e57049 => 0.8,
                _ => panic!("unexpected walk parameter {field}"),
            };
        }
        super::FIGHTER_PARAM_READS.with(|count| count.set(count.get() + 1));
        match key {
            super::native_params::PARAM_AIR_ACCEL_Y => 0.08,
            super::native_params::PARAM_AIR_SPEED_Y_STABLE => 2.0,
            super::native_params::PARAM_GROUND_BRAKE => 0.1,
            super::native_params::PARAM_DAMAGE_FLY_TOP_GRAVITY => 0.06,
            super::native_params::PARAM_DAMAGE_FLY_TOP_TERMINAL_SPEED => 1.2,
            _ => panic!("unexpected parameter {key}"),
        }
    }
    pub unsafe fn work_float(o: *mut Object, key: i32) -> f32 {
        use kirby_assist_core::fighters::native_states::work_ids as w;
        match key {
            w::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_REACTION_FRAME => actor(o).reaction,
            w::FIGHTER_GAMEWATCH_INSTANCE_WORK_ID_FLOAT_SPECIAL_LW_GAUGE => 0.0,
            w::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_SPEED_RESERVED_X => actor(o).velocity[0],
            w::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_SPEED_RESERVED_Y => actor(o).velocity[1],
            _ => panic!("unexpected work field {key}"),
        }
    }
    };
}

macro_rules! observation_adapter_state {
    () => {
struct Menu;
impl Menu {
    fn preview_slot(
        &self,
    ) -> Option<kirby_assist_core::fighters::fighter_profiles::presets::PresetSlot> {
        None
    }
}
struct State {
    session_route: SessionRouteState,
    combat: CombatState,
    presentation: PresentationState,
}
struct SessionRouteState {
    ledge_roster: Option<(FightersInGame, i64)>,
}
struct CombatState {
    ledge: kirby_assist_core::policies::ledge_trap::Runtime,
}
struct PresentationState {
    settings_menu: Option<Menu>,
}
static STATE: Mutex<State> = Mutex::new(State {
    session_route: SessionRouteState { ledge_roster: None },
    combat: CombatState {
        ledge: kirby_assist_core::policies::ledge_trap::Runtime::new(),
    },
    presentation: PresentationState {
        settings_menu: None,
    },
});
static PROFILES: OnceLock<FighterProfiles> = OnceLock::new();
static SEQUENCES: OnceLock<Mutex<SequenceLibrary>> = OnceLock::new();
static MANAGER_SLOT: AtomicUsize = AtomicUsize::new(0);
mod attack_sources {
    use super::*;
    pub fn projectiles(result: &mut Vec<kirby_assist_core::fighters::game_and_watch::ProjectileKey>) {
        SOURCES.with(|sources| {
            result.extend(sources.borrow().iter().filter(|a| matches!(a.id >> 28, 1 | 4))
                .map(|source| kirby_assist_core::fighters::game_and_watch::ProjectileKey {
                    id: source.id, generation: 1,
                }));
        });
    }
    pub fn forget(id: u32) {
        SOURCES.with(|sources| sources.borrow_mut().retain(|a| a.id != id));
    }
    pub fn sources() -> [Option<u32>; 32] {
        SOURCES.with(|sources| {
            let sources = sources.borrow();
            std::array::from_fn(|i| sources.get(i).map(|a| a.id))
        })
    }
}
    };
}

macro_rules! observation_sample_reads {
    () => {
    pub(crate) use crate::grabs;
    pub mod queries {
        pub unsafe fn fighter_body(object: *mut super::Object, _: f32)
            -> kirby_assist_core::shared::observations::projectile_geometry::Body {
            super::actor(object).body
        }
        pub unsafe fn fighter_grabs(object: *mut super::Object) -> Result<crate::grabs::Snapshot, crate::grabs::ReadError> {
            let actor = super::actor(object);
            let mut slots = [None; crate::grabs::CAPACITY];
            slots[0] = actor.grab?;
            Ok(crate::grabs::Snapshot { object: actor.id, count: usize::from(slots[0].is_some()), slots })
        }
        pub unsafe fn guard_bubble(object: *mut super::Object)
            -> Option<kirby_assist_core::shared::observations::projectile_geometry::GuardBubble> {
            super::actor(object).shield_bubble
        }
        pub unsafe fn bucket_inactive(_: *mut super::Object) -> bool { true }
    }
    pub unsafe fn search_active_part_count(object: *mut Object) -> u64 {
        actor(object).searches
    }
    pub unsafe fn target_vulnerability(object: *mut Object) -> Option<bool> {
        super::sampling::target_vulnerability(actor(object).whole_status, hit_status(object, 0))
    }
    pub unsafe fn fighter_attack_active(object: *mut Object) -> Option<bool> {
        Some(actor(object).active)
    }
    pub fn with_current<T>(read: impl FnOnce(&super::sampling::MatchSample, std::time::Instant) -> T) -> Option<T> {
        current().map(|sample| read(&sample, std::time::Instant::now()))
    }
    pub fn current() -> Option<super::sampling::MatchSample> {
        super::CURRENT_SAMPLE
            .with(|sample| sample.get())
            .filter(|sample| {
                sample
                    .fighter(sample.local, std::time::Instant::now())
                    .is_some()
            })
    }
    pub fn current_fighter(id: u32) -> Option<super::sampling::FighterSample> {
        with_current(|sample, now| sample.fighter(id, now)).flatten()
    }
    pub use kirby_assist_core::shared::native_input::controller_index;
    pub unsafe fn manager_pointer(slot: *const *mut Object) -> *mut Object {
        slot.read()
    }
    pub unsafe fn copy_attack_geometry(data: *const AttackGeometry) -> AttackGeometry {
        data.read()
    }
    };
}

macro_rules! observation_motion_reads {
    () => {
    pub unsafe fn scale(o: *mut Object) -> f32 {
        if super::INVALIDATE_GEOMETRY_ON_SCALE.with(|flag| flag.get()) {
            (*o.cast::<super::Actor>()).geometry.size = 0.;
        }
        actor(o).scale
    }
    pub unsafe fn motion_kind(o: *mut Object) -> u64 {
        actor(o).motion
    }
    pub unsafe fn motion_frame(o: *mut Object) -> f32 {
        actor(o).frame
    }
    pub unsafe fn motion_rate(_: *mut Object) -> f32 {
        1.
    }
    };
}
