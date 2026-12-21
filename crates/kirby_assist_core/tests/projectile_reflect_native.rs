//! Compile the production read-only adapter and its real ABI prefix on the host.
#![allow(dead_code, unexpected_cfgs)]
use kirby_assist_core as core_api;
#[path = "unit/mapper_model.rs"]
mod mapper_model;
use mapper_model::{mapped_literal_buttons};
use std::cell::{Cell, RefCell};
#[path = "../../../src/game_reader/native.rs"]
mod abi;
thread_local! {
    static OBJECTS:RefCell<Vec<Box<game_reader::Object>>>=const{RefCell::new(Vec::new())};
    static READS:Cell<usize>=const{Cell::new(0)};
    static GEOMETRY:Cell<usize>=const{Cell::new(0)};
    static JOINTS:Cell<usize>=const{Cell::new(0)};
    static STALE_ACCESSOR:Cell<u32>=const{Cell::new(u32::MAX)};
    static MISSING_GEOMETRY:Cell<u32>=const{Cell::new(u32::MAX)};
}
fn read() {
    READS.with(|v| v.set(v.get() + 1));
}
mod game_reader {
    pub fn object_pointer_aligned(object: *const Object) -> bool {
        !object.is_null() && object.is_aligned()
    }
    pub unsafe fn copy_attack_geometry(data: *const AttackGeometry) -> AttackGeometry {
        data.read()
    }
    pub use super::abi::{AttackGeometry, Vector3};
    pub use super::abi::attack_capabilities;
    pub mod queries {
        pub unsafe fn bucket_inactive(object: *mut super::Object) -> bool {
            (*object).bucket_inactive
        }
    }
    pub fn auto_reflect_available() -> bool { true }
    use super::*;
    #[repr(C)]
    pub struct Object {
        pub header: u64,
        pub id: u32,
        pub generation: u32,
        pub kind: i32,
        pub status: i32,
        pub situation: i32,
        pub stopped: bool,
        pub linked: bool,
        pub ready: bool,
        pub gauge: f32,
        pub bucket_inactive: bool,
        pub facing: f32,
        pub position: [f32; 3],
        pub velocity: [f32; 2],
        pub gravity: f32,
        pub team: u64,
        pub owner: u64,
        pub scale: f32,
        pub active: bool,
        pub attacks: bool,
        pub geometry: AttackGeometry,
        pub motion: u64,
        pub frame: f32,
        pub rate: f32,
    }
    impl Object {
        pub fn new(id: u32) -> Self {
            let mut geometry: AttackGeometry = unsafe { std::mem::zeroed() };
            geometry.y = 8.;
            geometry.size = 1.;
            geometry.situation = kirby_assist_core::fighters::native_states::situation::ATTACK_GROUND_MASK
                | kirby_assist_core::fighters::native_states::situation::ATTACK_AIR_MASK;
            geometry.reflectable = 1;
            geometry.target_category = 0x1f;
            geometry.target_part = 0x1f;
            geometry.shield = 1;
            geometry.properties_known = 1;
            Self {
                header: 0,
                id,
                generation: 1,
                kind: 0,
                status: kirby_assist_core::fighters::native_states::status::WAIT,
                situation: kirby_assist_core::fighters::native_states::situation::GROUND,
                stopped: false,
                linked: false,
                ready: true,
                gauge: 0.,
                bucket_inactive: true,
                facing: 1.,
                position: [0.; 3],
                velocity: [0.; 2],
                gravity: 0.1,
                team: 1,
                owner: u64::MAX,
                scale: 1.,
                active: true,
                attacks: true,
                geometry,
                motion: 1,
                frame: 0.,
                rate: 1.,
            }
        }
    }
    pub unsafe fn is_active(id: u32) -> bool {
        read();
        let p = module_accessor(id);
        !p.is_null() && (*p).active
    }
    pub unsafe fn module_accessor(id: u32) -> *mut Object {
        read();
        OBJECTS.with(|v| {
            v.borrow()
                .iter()
                .find(|o| o.id == id)
                .map_or(std::ptr::null_mut(), |o| (&**o as *const Object).cast_mut())
        })
    }
    pub unsafe fn battle_object_id(object: *mut Object) -> u32 {
        let id = (*object).id;
        if STALE_ACCESSOR.with(Cell::get) == id { id + 1 } else { id }
    }
    pub unsafe fn work_float(o: *mut Object, key: i32) -> f32 {
        read();
        assert_eq!(key, 0x4c);
        (*o).gauge
    }
    pub unsafe fn transition_enabled(o: *mut Object, key: i32) -> bool {
        read();
        assert_eq!(
            key,
            kirby_assist_core::fighters::native_states::transition_terms::CONT_SPECIAL_LW
        );
        (*o).ready
    }
    pub unsafe fn team_owner_id(o: *mut Object) -> u64 {
        read();
        (*o).owner
    }
    pub unsafe fn scale(o: *mut Object) -> f32 {
        read();
        (*o).scale
    }
    pub unsafe fn pos_z(o: *mut Object) -> f32 {
        read();
        (*o).position[2]
    }
    pub unsafe fn fighter_attack_active(o: *mut Object) -> Option<bool> {
        read();
        Some((*o).attacks)
    }
    pub unsafe fn attack_active(o: *mut Object, _: i32, _: bool) -> bool {
        read();
        (*o).attacks
    }
    pub unsafe fn copied_attack_geometry(o: *mut Object, slot: i32, secondary: bool) -> Option<AttackGeometry> {
        let data = attack_geometry(o, slot, secondary);
        (!data.is_null() && data.is_aligned()).then(|| copy_attack_geometry(data))
    }
    pub unsafe fn attack_geometry(o: *mut Object, _: i32, _: bool) -> *const AttackGeometry {
        GEOMETRY.with(|v| v.set(v.get() + 1));
        if MISSING_GEOMETRY.with(Cell::get) == (*o).id {
            std::ptr::null()
        } else {
            &(*o).geometry
        }
    }
    pub unsafe fn joint_position(
        o: *mut Object,
        _: u64,
        local: *const Vector3,
        out: *mut Vector3,
        _: bool,
    ) {
        JOINTS.with(|v| v.set(v.get() + 1));
        (*out).x = (*o).position[0] + (*local).x * (*o).scale * (*o).facing;
        (*out).y = (*o).position[1] + (*local).y * (*o).scale;
        (*out).z = (*o).position[2] + (*local).z * (*o).scale;
    }
}
mod frame {
    use super::*;
    pub struct FrameReads;
    impl FrameReads {
        pub unsafe fn body(&self, _: *mut game_reader::Object, _: bool)
            -> kirby_assist_core::shared::observations::projectile_geometry::Body {
            kirby_assist_core::shared::observations::projectile_geometry::Body::Unsupported
        }
        pub unsafe fn scale(&self, o: *mut game_reader::Object) -> f32 {
            game_reader::scale(o)
        }
        pub unsafe fn air_physics(
            &self, o: *mut game_reader::Object, _steep: bool,
        ) -> Option<kirby_assist_core::shared::observations::gameplay::AirPhysics> {
            kirby_assist_core::shared::observations::gameplay::AirPhysics::new((*o).gravity, 2.)
        }
        pub unsafe fn fighter_kind(&self, o: *mut game_reader::Object) -> i32 {
            read();
            (*o).kind
        }
        pub unsafe fn status_kind(&self, o: *mut game_reader::Object) -> i32 {
            read();
            (*o).status
        }
        pub unsafe fn situation_kind(&self, o: *mut game_reader::Object) -> i32 {
            read();
            (*o).situation
        }
        pub unsafe fn capture_link(&self, o: *mut game_reader::Object) -> bool {
            read();
            (*o).linked
        }
        pub unsafe fn is_stop(&self, o: *mut game_reader::Object) -> bool {
            read();
            (*o).stopped
        }
        pub unsafe fn facing(&self, o: *mut game_reader::Object) -> f32 {
            read();
            (*o).facing
        }
        pub unsafe fn motion_kind(&self, o: *mut game_reader::Object) -> u64 {
            read();
            (*o).motion
        }
        pub unsafe fn motion_frame(&self, o: *mut game_reader::Object) -> f32 {
            read();
            (*o).frame
        }
        pub unsafe fn motion_rate(&self, o: *mut game_reader::Object) -> f32 {
            read();
            (*o).rate
        }
        pub fn projectile_sources(&self) -> Vec<kirby_assist_core::shared::observations::projectiles::ProjectileKey> {
            super::attack_sources::projectiles()
        }
        pub unsafe fn projectile_information(
            &self,
            key: kirby_assist_core::shared::observations::projectiles::ProjectileKey,
        ) -> Option<kirby_assist_core::shared::observations::projectiles::ProjectileInformation> {
            let id = key.id;
            if !matches!(id >> 28, 1 | 4) || !game_reader::is_active(id) { return None; }
            let object = game_reader::module_accessor(id);
            if !game_reader::object_pointer_aligned(object) || game_reader::battle_object_id(object) != id {
                return None;
            }
            let value = kirby_assist_core::shared::observations::projectiles::ProjectileInformation {
                key, kind: self.fighter_kind(object), status: self.status_kind(object),
                team: self.team(object), stopped: self.is_stop(object),
                position: [self.pos_x(object), self.pos_y(object)],
                velocity: [self.speed_x(object), self.speed_y(object)],
            };
            (game_reader::is_active(id) && game_reader::module_accessor(id) == object
                && game_reader::battle_object_id(object) == id
                && value.position.iter().chain(value.velocity.iter()).all(|v| v.is_finite()))
                .then_some(value)
        }
        pub fn roster(&self) -> Option<kirby_assist_core::shared::observations::battle_objects::FightersInGame> {
            Some(OBJECTS.with(|v| std::array::from_fn(|i| v.borrow().get(i).map(|o| o.id))))
        }
        pub unsafe fn pos_x(&self, o: *mut game_reader::Object) -> f32 {
            read();
            (*o).position[0]
        }
        pub unsafe fn pos_y(&self, o: *mut game_reader::Object) -> f32 {
            read();
            (*o).position[1]
        }
        pub unsafe fn speed_x(&self, o: *mut game_reader::Object) -> f32 {
            read();
            (*o).velocity[0]
        }
        pub unsafe fn speed_y(&self, o: *mut game_reader::Object) -> f32 {
            read();
            (*o).velocity[1]
        }
        pub unsafe fn team(&self, o: *mut game_reader::Object) -> u64 {
            read();
            (*o).team
        }
        pub unsafe fn hostile_to(&self, o: *mut game_reader::Object, team: u64) -> bool {
            self.team(o) != team
        }
        pub unsafe fn hostile_fighter(
            &self,
            id: u32,
            own_id: u32,
            team: u64,
        ) -> Option<*mut game_reader::Object> {
            if id == own_id || id >> 28 != 0 || !game_reader::is_active(id) {
                return None;
            }
            let fighter = game_reader::module_accessor(id);
            (game_reader::object_pointer_aligned(fighter)
                && game_reader::battle_object_id(fighter) == id
                && self.hostile_to(fighter, team))
            .then_some(fighter)
        }
    }
}
mod attack_sources {
    pub fn forget(_: u32) {}
    pub fn projectiles() -> Vec<kirby_assist_core::fighters::game_and_watch::ProjectileKey> {
        use kirby_assist_core::fighters::game_and_watch::ProjectileKey;
        super::OBJECTS.with(|v| v.borrow().iter()
            .map(|o| ProjectileKey { id: o.id, generation: o.generation }).collect())
    }
}
#[path = "../../../src/game_reader/adapters/hitboxes.rs"]
mod hitboxes;

#[path = "../../../src/game_reader/adapters/defense.rs"]
mod defense;
use defense::{counter, reflect};
use kirby_assist_core::fighters::fighter_tuning::Tuning;
use kirby_assist_core::fighters::game_and_watch::Config;
fn config() -> Config {
    let mut t = Tuning::default();
    t.set("reflect_default", "true").unwrap();
    Config::for_fighter(28, t).unwrap()
}
fn reset() -> Box<game_reader::Object> {
    OBJECTS.with(|v| v.borrow_mut().clear());
    READS.with(|v| v.set(0));
    GEOMETRY.with(|v| v.set(0));
    JOINTS.with(|v| v.set(0));
    STALE_ACCESSOR.with(|v| v.set(u32::MAX));
    MISSING_GEOMETRY.with(|v| v.set(u32::MAX));
    Box::new(game_reader::Object::new(1))
}
fn tracked_shot() -> kirby_assist_core::fighters::game_and_watch::ReflectionTargets {
    let mut targets = kirby_assist_core::fighters::game_and_watch::ReflectionTargets::default();
    targets.tracked = attack_sources::projectiles().into_iter().find(|key| key.id == 0x10000002);
    assert!(targets.tracked.is_some());
    targets
}
fn projectile(edit: impl FnOnce(&mut game_reader::Object)) {
    let mut p = Box::new(game_reader::Object::new(0x10000002));
    p.team = 2;
    p.position[0] = 41.;
    p.velocity[0] = -5.;
    edit(&mut p);
    OBJECTS.with(|v| v.borrow_mut().push(p));
}
fn counter_config() -> kirby_assist_core::policies::counter::Config {
    kirby_assist_core::policies::counter::Config {
        startup: 5., input_delay: 0., margin: 2.,
        half_width: 5., height: 16., half_depth: 5.,
    }
}
fn counter_enemy(edit: impl FnOnce(&mut game_reader::Object)) {
    let mut enemy = Box::new(game_reader::Object::new(7));
    enemy.kind = kirby_assist_core::fighters::fighter_kinds::MARIO;
    enemy.team = 2;
    enemy.status = kirby_assist_core::fighters::native_states::status::ATTACK_AIR;
    enemy.motion = kirby_assist_core::shared::timing::motion_hash("attack_air_n");
    enemy.frame = 6.;
    enemy.position[0] = 12.;
    enemy.velocity[0] = -1.;
    enemy.geometry.power = 10.;
    edit(&mut enemy);
    OBJECTS.with(|v| v.borrow_mut().push(enemy));
}
#[test]
fn acquisition_checks_every_slot_even_when_geometry_is_missing() {
    let mut source = reset();
    MISSING_GEOMETRY.with(|v| v.set(source.id));
    let mut attacks = hitboxes::AttackScan::new(&mut *source);
    for _ in 0..8 {
        assert!(matches!(unsafe { attacks.next() }, Some(hitboxes::ActiveAttack::Unavailable)));
    }
    assert!(unsafe { attacks.next() }.is_none());
    assert_eq!(GEOMETRY.with(Cell::get), 8);
    source.attacks = false;
    let mut attacks = hitboxes::AttackScan::new(&mut *source);
    assert!(unsafe { attacks.next() }.is_none());
}

#[test]
fn acquisition_keeps_geometry_current_and_scale_local_to_one_source_scan() {
    let mut source = reset();
    let reads = frame::FrameReads;
    let mut attacks = hitboxes::AttackScan::new(&mut *source);
    let Some(hitboxes::ActiveAttack::Copied(data)) = (unsafe { attacks.next() }) else { panic!("missing active geometry") };
    let first = unsafe { attacks.geometry(&reads, data, [0.; 2]) }.unwrap();
    source.position[0] = 10.;
    source.scale = 2.;
    let second = unsafe { attacks.geometry(&reads, data, [0.; 2]) }.unwrap();
    assert_eq!(second.start[0], first.start[0] + 10., "joint positions cannot be cached across reads");
    assert_eq!(second.radius, first.radius, "source scale is acquired once per scan");
    let mut refreshed = hitboxes::AttackScan::new(&mut *source);
    let third = unsafe { refreshed.geometry(&reads, data, [0.; 2]) }.unwrap();
    assert_eq!(third.radius, first.radius * 2., "a new scan refreshes scale");
}

#[test]
fn shared_conversion_uses_native_transformed_endpoints_and_rejects_missing_facts() {
    let mut own = reset();
    own.position = [20., 3., 2.];
    own.scale = 2.;
    own.facing = -1.;
    own.geometry.x = 4.;
    own.geometry.x2 = 8.;
    own.geometry.y2 = 2.;
    let data = own.geometry;
    let hit = unsafe { hitboxes::world_geometry(&mut *own, data, 2., [3., -1.]) }.unwrap();
    assert_eq!(hit.start, [12., 19., 2.]);
    assert_eq!(hit.end, [4., 7., 2.]);
    assert_eq!(hit.radius, 2.);
    assert_eq!(hit.velocity, [3., -1.]);
    own.position[2] = f32::NAN;
    assert!(unsafe { hitboxes::world_geometry(&mut *own, data, 2., [0.; 2]) }.is_none());
    assert!(unsafe { hitboxes::world_geometry(&mut *own, data, 0., [0.; 2]) }.is_none());
    assert!(hitboxes::situation_mask(-1).is_none());
}

#[test]
fn projectile_classification_uses_copied_information() {
    use kirby_assist_core::shared::observations::battle_objects as objects;
    let _own = reset();
    for (id, kind, status, expected) in [
        (0x40000001, 0, 0, Some(true)),
        (0x10000001, 0, 0, Some(true)),
        (0x10000001, objects::WEAPON_KIND_ROSETTA_TICO, 0, Some(false)),
        (0x10000001, objects::WEAPON_KIND_PIKMIN_PIKMIN, 0, Some(true)),
        (0x10000001, objects::WEAPON_KIND_PIKMIN_PIKMIN,
            kirby_assist_core::fighters::native_states::status::LANDING_LIGHT, Some(false)),
        (1, 0, 0, None),
    ] {
        OBJECTS.with(|v| v.borrow_mut().clear());
        projectile(|object| { object.id = id; object.kind = kind; object.status = status; });
        let key = kirby_assist_core::shared::observations::projectiles::ProjectileKey { id, generation: 1 };
        assert_eq!(unsafe { frame::FrameReads.projectile_information(key) }.map(|info| info.projectile()), expected);
    }
}

#[test]
fn counter_pose_tracking_rearms_same_move_after_recovery_while_own_special_is_locked() {
    use kirby_assist_core::policies::counter::Counter;
    use kirby_assist_core::fighters::native_states::status;
    let mut own = reset();
    counter_enemy(|_| {});
    let mut policy = Counter::new();
    let mut poses = [None; 16];
    let (_, context, threat) = unsafe {
        counter::observe_tracked(&frame::FrameReads, &mut *own, 1,
            kirby_assist_core::fighters::fighter_kinds::LUCINA, Some(counter_config()), true, &mut poses).unwrap()
    };
    let attack = threat.unwrap();
    assert!(poses.contains(&Some((attack.id, attack.status, attack.motion, attack.frame))));
    for pose in poses.into_iter().flatten() {
        policy.observe_attacker_pose(pose);
    }
    policy.sample(true, Some(counter_config()), context, threat);
    policy.mapped();
    policy.finished(status::SPECIAL_LW, 1.);
    own.ready = false;
    OBJECTS.with(|objects| { objects.borrow_mut()[0].motion = 1; objects.borrow_mut()[0].status = status::WAIT; });
    for pose in unsafe { counter::attacker_poses(&frame::FrameReads, &mut *own, 1) }.into_iter().flatten() {
        policy.observe_attacker_pose(pose);
    }
    OBJECTS.with(|objects| {
        let mut objects = objects.borrow_mut();
        let enemy = &mut objects[0];
        enemy.motion = threat.unwrap().motion;
        enemy.status = threat.unwrap().status;
        enemy.frame = threat.unwrap().frame;
    });
    own.ready = true;
    let (config, context, next) = unsafe {
        counter::observe(&frame::FrameReads, &mut *own, 1,
            kirby_assist_core::fighters::fighter_kinds::LUCINA, Some(counter_config()), true).unwrap()
    };
    assert_ne!(policy.sample(true, Some(config), context, next).requested, 0);
}

#[test]
fn counter_scales_finite_defender_sizes_and_rejects_invalid_scale() {
    for (scale, expected) in [
        (0.5, false),
        (2., true),
        (f32::NAN, false),
        (0., false),
        (f32::INFINITY, false),
    ] {
        let mut own = reset();
        own.scale = scale;
        counter_enemy(|_| {});
        let (_, _, threat) = unsafe {
            counter::observe(
                &frame::FrameReads,
                &mut *own,
                1,
                kirby_assist_core::fighters::fighter_kinds::LUCINA,
                Some(counter_config()),
                true,
            )
        }
        .unwrap();
        assert_eq!(threat.is_some(), expected, "scale {scale}");
        assert_eq!(
            GEOMETRY.with(Cell::get),
            if scale == 0.5 || scale == 2. { 8 } else { 0 }
        );
    }
}

#[test]
fn counter_movement_and_air_accept_input_fallback_but_landing_requires_native_permission() {
    use kirby_assist_core::fighters::native_states::situation;
    use kirby_assist_core::fighters::native_states::status;
    for (state, air) in [
        (status::WAIT, false),
        (status::WALK, false),
        (status::DASH, false),
        (status::RUN, false),
        (status::TURN_RUN_BRAKE, false),
        (status::JUMP_SQUAT, false),
        (status::LANDING, false),
        (status::JUMP, true),
        (status::FALL, true),
    ] {
        let mut own = reset();
        own.status = state;
        own.situation = if air {
            situation::AIR
        } else {
            situation::GROUND
        };
        own.ready = false;
        counter_enemy(|_| {});
        let (_, context, threat) = unsafe {
            counter::observe(
                &frame::FrameReads,
                &mut *own,
                1,
                kirby_assist_core::fighters::fighter_kinds::LUCINA,
                Some(counter_config()),
                true,
            )
        }
        .unwrap();
        let expected = state != status::LANDING;
        assert_eq!(context.can_special, expected);
        assert_eq!(threat.is_some(), expected);
        assert_eq!(GEOMETRY.with(Cell::get), if expected { 8 } else { 0 });
    }
}
#[test]
fn guard_and_counter_respect_target_masks_shield_flag_and_fixed_radius() {
    use hitboxes::{AttackScan, DamageSlot};
    use kirby_assist_core::fighters::native_states::situation::GROUND;
    let mut source = game_reader::Object::new(2);
    source.scale = 2.;
    source.geometry.power = 5.;
    let scan = |source: &mut game_reader::Object, guard| unsafe {
        AttackScan::new(source).next_damage(&frame::FrameReads, GROUND, [0.; 2], guard).unwrap()
    };
    assert!(matches!(scan(&mut source, true), DamageSlot::Hitbox(h) if h.radius == 2.));
    source.geometry.no_scale = 1;
    source.geometry.shield = 0;
    assert!(matches!(scan(&mut source, true), DamageSlot::Miss));
    assert!(matches!(scan(&mut source, false), DamageSlot::Hitbox(h) if h.radius == 1.));
    source.geometry.catch_only = 1;
    assert!(matches!(scan(&mut source, false), DamageSlot::Miss));
    source.geometry.catch_only = 0;
    source.geometry.target_part = 0;
    assert!(matches!(scan(&mut source, false), DamageSlot::Miss));
    source.geometry.target_part = 0x80;
    assert!(matches!(scan(&mut source, false), DamageSlot::Unknown));
    source.geometry.target_part = 31;
    source.geometry.properties_known = 0;
    assert!(matches!(scan(&mut source, false), DamageSlot::Unknown));
    assert!(abi::attack_capabilities(&source.geometry).is_none());
}

#[test]
fn active_or_unverified_bucket_prevents_a_second_special() {
    let mut own = reset();
    projectile(|p| p.geometry.absorbable = 1);
    for inactive in [true, false] {
        own.bucket_inactive = inactive;
        let observation = unsafe {
            reflect::observe(&frame::FrameReads, &mut *own, 1, 28, Some(config()), None, true)
        };
        assert_eq!(observation.and_then(|(_, _, threat)| threat).is_some(), inactive);
    }
}

#[test]
fn counter_normal_attacks_do_not_depend_on_unverified_capability_bytes() {
    use kirby_assist_core::policies::counter::Counter;
    use kirby_assist_core::fighters::native_states::status;
    use kirby_assist_core::fighters::native_states::situation;
    use kirby_assist_core::shared::native_input::MAPPER_B;
    for reflectable in [0, 1, 255] {
        for (height, mask, expected) in [(0., situation::ATTACK_GROUND_MASK, true),
            (40., situation::ATTACK_GROUND_MASK, false), (0., situation::ATTACK_AIR_MASK, false)] {
            let mut own = reset();
            counter_enemy(|e| {
                e.status = status::ATTACK_S3;
                e.situation = situation::GROUND;
                e.motion = kirby_assist_core::shared::timing::motion_hash("attack_s3_s");
                e.position = [4., height, 0.];
                e.velocity = [0.; 2];
                e.geometry.situation = mask;
                e.geometry.reflectable = reflectable;
            });
            let (config, context, threat) = unsafe { counter::observe(
                &frame::FrameReads, &mut *own, 1,
                kirby_assist_core::fighters::fighter_kinds::LUCINA, Some(counter_config()), true,
            ) }.unwrap();
            let out = Counter::new().sample(true, Some(config), context, threat);
            assert_eq!(out.requested == MAPPER_B, expected, "reflectable={reflectable}, height={height}, mask={mask}");
        }
    }
}

#[test]
fn counter_requires_live_geometry_and_rejects_root_startup_or_unknown_facts() {
    for scenario in 0..9 {
        let mut own = reset();
        counter_enemy(|e| match scenario {
            1 => {
                e.attacks = false;
                e.frame = 0.;
            }
            2 => e.stopped = true,
            3 => e.frame = 100.,
            4 => e.geometry.size = f32::NAN,
            5 => e.motion = 0,
            6 => e.active = false,
            7 => {
                e.attacks = false;
                e.motion = 999;
            }
            8 => {
                e.attacks = false;
                e.stopped = true;
            }
            _ => {}
        });
        let (_, _, threat) = unsafe {
            counter::observe(
                &frame::FrameReads,
                &mut *own,
                1,
                kirby_assist_core::fighters::fighter_kinds::LUCINA,
                Some(counter_config()),
                true,
            )
        }
        .unwrap();
        assert_eq!(
            threat.is_some(),
            matches!(scenario, 0 | 3),
            "scenario {scenario}: {threat:?}"
        );
    }
}
#[test]
fn full_roster_counter_scan_inspects_every_attack_and_keeps_close_contact() {
    for missing in [false, true] {
        let mut own = reset();
        for id in 7..23 {
            counter_enemy(|e| {
                e.id = id;
                if id == 22 {
                    e.position[0] = 0.;
                }
            });
        }
        if missing {
            MISSING_GEOMETRY.with(|v| v.set(21));
        }
        let (_, context, threat) = unsafe {
            counter::observe(
                &frame::FrameReads,
                &mut *own,
                1,
                kirby_assist_core::fighters::fighter_kinds::LUCINA,
                Some(counter_config()),
                true,
            )
        }
        .unwrap();
        assert_eq!(GEOMETRY.with(Cell::get), 16 * 8);
        {
            assert_eq!(threat.unwrap().id, 22);
            assert_eq!(threat.unwrap().in_frames, 0.);
            let output = kirby_assist_core::policies::counter::Counter::new().sample(
                true,
                Some(counter_config()),
                context,
                threat,
            );
            assert_eq!(output.requested, kirby_assist_core::shared::native_input::MAPPER_B);
        }
    }
}
#[test]
fn imminent_attacker_is_selected_for_best_effort_counter_before_later_candidate() {
    let mut own = reset();
    counter_enemy(|_| {});
    counter_enemy(|e| { e.id = 8; e.position[0] = 8.; });
    let (_, _, threat) = unsafe {
        counter::observe(&frame::FrameReads, &mut *own, 1,
            kirby_assist_core::fighters::fighter_kinds::LUCINA, Some(counter_config()), true)
    }.unwrap();
    assert_eq!(threat.unwrap().id, 8);
}
#[test]
fn unknown_catalog_timing_keeps_observed_melee_contact() {
    let mut own = reset();
    counter_enemy(|_| {});
    counter_enemy(|e| {
        e.id = 8;
        e.motion = 999;
        e.position[0] = 4.;
    });
    let (_, _, threat) = unsafe {
        counter::observe(&frame::FrameReads, &mut *own, 1,
            kirby_assist_core::fighters::fighter_kinds::LUCINA, Some(counter_config()), true)
    }.unwrap();
    assert_eq!(threat.unwrap().id, 8);
}

#[test]
fn unreadable_competitors_preserve_known_counter_and_projectile_reflection() {
    let mut own = reset();
    counter_enemy(|_| {});
    counter_enemy(|e| {
        e.id = 8;
        e.geometry.x = f32::NAN;
    });
    assert_eq!(
        unsafe {
            counter::observe(
                &frame::FrameReads,
                &mut *own,
                1,
                kirby_assist_core::fighters::fighter_kinds::LUCINA,
                Some(counter_config()),
                true,
            )
        }
        .unwrap()
        .2
        .unwrap()
        .id,
        7
    );

    let mut own = reset();
    projectile(|_| {});
    projectile(|p| {
        p.id += 1;
        p.geometry.x = f32::NAN;
    });
    assert_eq!(unsafe {
        reflect::observe(
            &frame::FrameReads,
            &mut *own,
            1,
            28,
            Some(config()),
            None,
            true,
        )
    }
    .unwrap()
    .2
    .unwrap().id, 0x10000002);
}

#[test]
fn projectile_geometry_is_not_culled_by_its_distant_root() {
    let mut own = reset();
    projectile(|p| {
        p.position[0] = 241.;
        p.geometry.x = -200.;
    });
    let (_, _, threat) = unsafe {
        reflect::observe(&frame::FrameReads, &mut *own, 1, 28,
            Some(config()), None, true)
    }.unwrap();
    assert_eq!(threat.unwrap().in_frames, 7.);
}

#[test]
fn counter_contact_respects_delay_approach_and_defender_situation() {
    use kirby_assist_core::fighters::native_states::situation;
    for air in [false, true] {
        for delay in [0., 2.] {
            let mut own = reset();
            if air {
                own.situation = situation::AIR;
                own.status = kirby_assist_core::fighters::native_states::status::FALL;
            }
            counter_enemy(|e| e.facing = -1.);
            let mut config = counter_config();
            config.input_delay = delay;
            let (_, _, threat) = unsafe {
                counter::observe(&frame::FrameReads, &mut *own, 1,
                    kirby_assist_core::fighters::fighter_kinds::LUCINA, Some(config), true)
            }.unwrap();
            assert!(threat.is_some(), "air={air}, delay={delay}");
        }
    }
}
#[test]
fn live_contact_delivers_down_b_without_root_distance_or_catalog_admission() {
    use kirby_assist_core::policies::counter::Counter;
    use kirby_assist_core::shared::native_input::MAPPED_SPECIAL;
    use kirby_assist_core::shared::native_input::MAPPER_B;
    for distant_root in [false, true] {
        let mut own = reset();
        counter_enemy(|e| {
            e.motion = 999;
            e.position[0] = if distant_root { 200.0 } else { 4.0 };
            e.geometry.x = if distant_root { -196.0 } else { 0.0 };
            e.velocity = [0.0; 2];
        });
        let (config, context, threat) = unsafe { counter::observe(&frame::FrameReads, &mut *own, 1,
            kirby_assist_core::fighters::fighter_kinds::LUCINA, Some(counter_config()), true) }.unwrap();
        assert_eq!(threat.unwrap().in_frames, 0.0);
        let mut policy = Counter::new();
        let output = policy.sample(true, Some(config), context, threat);
        assert_eq!(output.requested, MAPPER_B);
        assert_eq!(output.stick, Some([0.0, -1.0]));
        assert_ne!(mapped_literal_buttons(0, output.requested) & MAPPED_SPECIAL, 0);
        policy.mapped();
        assert!(policy.awaiting_receipt());
    }
}

#[test]
fn movement_prediction_reaches_counter_delivery_in_running_and_falling_states() {
    use kirby_assist_core::policies::counter::Counter;
    use kirby_assist_core::shared::native_input::MAPPER_B;
    use kirby_assist_core::fighters::native_states::situation;
    use kirby_assist_core::fighters::native_states::status;
    for mode in 0..4 {
        let mut own = reset();
        own.status = if mode == 0 { status::RUN } else { status::FALL };
        own.situation = if mode == 0 { situation::GROUND } else { situation::AIR };
        own.gravity = 1.0;
        own.position[1] = if mode == 0 { 0.0 } else { 14.0 };
        own.velocity = match mode { 0 => [2.0, 0.0], 2 => [0.0, -8.0], 3 => [-4.0, 0.0], _ => [0.0; 2] };
        counter_enemy(|e| {
            e.position[0] = if mode == 0 { 18.0 } else { 0.0 };
            e.velocity = [0.0; 2];
        });
        let (config, context, threat) = unsafe {
            counter::observe(&frame::FrameReads, &mut *own, 1,
                kirby_assist_core::fighters::fighter_kinds::LUCINA, Some(counter_config()), true)
        }.unwrap();
        let output = Counter::new().sample(true, Some(config), context, threat);
        if mode == 3 {
            assert!(threat.is_none(), "drifting away must not counter");
            assert_eq!(output.requested, 0);
        } else {
            assert!(threat.unwrap().in_frames > 0.0);
            assert_eq!(output.requested, MAPPER_B, "mode {mode}");
            assert_eq!(output.stick, Some([0.0, -1.0]));
        }
    }
}

#[test]
fn projectile_counter_uses_hostile_geometry_independently_of_unverified_owner_distance() {
    for scenario in 0..7 {
        let mut own = reset();
        counter_enemy(|e| {
            e.attacks = false;
            e.position[0] = if scenario == 1 { 200.0 } else { 70.0 };
            e.active = scenario != 3;
            if scenario == 4 {
                e.team = 3;
            }
        });
        projectile(|p| {
            p.owner = match scenario {
                2 => u64::MAX,
                5 => 1,
                _ => 7,
            };
            p.geometry.power = 10.0;
            p.position[0] = if scenario == 6 { 400.0 } else { 4.0 };
            p.velocity = [0.0; 2];
        });
        let (_, _, threat) = unsafe {
            counter::observe(
                &frame::FrameReads,
                &mut *own,
                1,
                kirby_assist_core::fighters::fighter_kinds::LUCINA,
                Some(counter_config()),
                true,
            )
        }
        .unwrap();
        assert_eq!(
            threat.map(|t| t.id),
            (scenario != 6).then_some(0x10000002),
            "scenario {scenario}"
        );
    }
}

#[test]
fn disabled_unsupported_and_unconfigured_modes_make_zero_native_queries() {
    let mut own = reset();
    for _ in 0..1000 {
        unsafe {
            assert!(
                reflect::observe(&frame::FrameReads, &mut *own, 1, 28, None, None, true).is_none()
            );
            assert!(reflect::observe(
                &frame::FrameReads,
                &mut *own,
                1,
                22,
                Some(config()),
                None,
                true
            )
            .is_none());
            assert!(reflect::observe(
                &frame::FrameReads,
                &mut *own,
                1,
                28,
                Some(config()),
                None,
                false
            )
            .is_none());
        }
    }
    assert_eq!(READS.with(Cell::get), 0);
    // An enabled fighter with no remembered projectile also has no native work.
    for _ in 0..1000 {
        assert!(unsafe {
            reflect::observe(
                &frame::FrameReads,
                &mut *own,
                1,
                28,
                Some(config()),
                None,
                true,
            )
        }
        .is_none());
    }
    assert_eq!(READS.with(Cell::get), 0);
}
#[test]
fn busy_captured_full_unready_and_shielding_states_never_read_projectile_geometry() {
    for status in [
        kirby_assist_core::fighters::native_states::status::GUARD_ON,
        kirby_assist_core::fighters::native_states::status::GUARD,
        kirby_assist_core::fighters::native_states::status::GUARD_DAMAGE,
        kirby_assist_core::fighters::native_states::status::ESCAPE_F,
        kirby_assist_core::fighters::native_states::status::CATCH,
        kirby_assist_core::fighters::native_states::status::CATCH_JUMP,
        kirby_assist_core::fighters::native_states::status::DAMAGE,
        kirby_assist_core::fighters::native_states::status::DOWN,
        kirby_assist_core::fighters::native_states::status::CLIFF_CATCH_MOVE,
        kirby_assist_core::fighters::native_states::status::SPECIAL_HI,
        kirby_assist_core::fighters::native_states::fighter_status::GAMEWATCH_SPECIAL_LW_SHOOT,
    ] {
        let mut own = reset();
        own.status = status;
        projectile(|_| {});
        assert!(unsafe {
            reflect::observe(
                &frame::FrameReads,
                &mut *own,
                1,
                28,
                Some(config()),
                None,
                true,
            )
        }
        .is_none());
        assert_eq!(GEOMETRY.with(Cell::get), 0);
    }
    for case in 0..3 {
        let mut own = reset();
        match case {
            0 => own.gauge = 3.,
            1 => own.linked = true,
            _ => {
                own.ready = false;
                own.status = kirby_assist_core::fighters::native_states::status::LANDING;
            }
        };
        projectile(|_| {});
        assert!(unsafe {
            reflect::observe(
                &frame::FrameReads,
                &mut *own,
                1,
                28,
                Some(config()),
                None,
                true,
            )
        }
        .is_none());
        assert_eq!(GEOMETRY.with(Cell::get), 0);
    }
}
#[test]
fn actual_capability_team_situation_and_active_geometry_filter_the_incoming_shot() {
    for rejected in 0..8 {
        let mut own = reset();
        projectile(|p| match rejected {
            0 => p.geometry.target_category = 0x1e,
            1 => p.geometry.reflectable = 0,
            2 => p.team = 1,
            3 => {
                p.geometry.situation = kirby_assist_core::fighters::native_states::situation::ATTACK_AIR_MASK
            }
            4 => p.active = false,
            5 => p.attacks = false,
            6 => p.geometry.size = f32::NAN,
            _ => p.position[2] = 50.,
        });
        let observation = unsafe {
            reflect::observe(
                &frame::FrameReads,
                &mut *own,
                1,
                28,
                Some(config()),
                None,
                true,
            )
        };
        if rejected == 6 {
            assert!(observation.is_none(), "invalid geometry is not proof of safety");
        } else {
            assert!(observation.unwrap().2.is_none(), "rejected source {rejected}");
        }
    }
    let mut own = reset();
    projectile(|p| p.generation = 17);
    let (_, _, threat) = unsafe {
        reflect::observe(
            &frame::FrameReads,
            &mut *own,
            1,
            28,
            Some(config()),
            None,
            true,
        )
    }
    .unwrap();
    assert_eq!(threat.unwrap().in_frames, 7.);
    assert_eq!(
        threat.unwrap().generation,
        17,
        "native attack identity must reach admission"
    );
    let mut own = reset();
    projectile(|p| {
        p.geometry.reflectable = 0;
        p.geometry.absorbable = 1;
    });
    assert!(unsafe {
        reflect::observe(
            &frame::FrameReads,
            &mut *own,
            1,
            28,
            Some(config()),
            None,
            true,
        )
    }
    .unwrap()
    .2
    .is_some());
}
#[test]
fn crowded_projectiles_are_all_checked_before_hitstop() {
    let mut own = reset();
    OBJECTS.with(|v| {
        for index in 0..50 {
            let mut p = Box::new(game_reader::Object::new(0x10000002 + index));
            p.team = 2;
            p.position[0] = 41.;
            p.velocity[0] = -5.;
            v.borrow_mut().push(p);
        }
    });
    let (_, _, threat) = unsafe {
        reflect::observe(
            &frame::FrameReads,
            &mut *own,
            1,
            28,
            Some(config()),
            None,
            true,
        )
    }.unwrap();
    assert_eq!(threat.unwrap().id, 0x10000002);
    assert_eq!(GEOMETRY.with(Cell::get), 50 * 8);
    assert!(JOINTS.with(Cell::get) >= 50 * 8);
    let mut own = reset();
    own.status = kirby_assist_core::fighters::native_states::fighter_status::GAMEWATCH_SPECIAL_LW_WAIT;
    own.stopped = true;
    projectile(|_| {});
    let (_, context, threat) = unsafe {
        reflect::observe(
            &frame::FrameReads,
            &mut *own,
            1,
            28,
            Some(config()),
            Some(&tracked_shot()),
            true,
        )
    }
    .unwrap();
    assert!(context.stopped);
    assert!(threat.is_none());
    assert_eq!(GEOMETRY.with(Cell::get), 0);
}

#[test]
fn an_existing_target_is_not_replaced_by_another_projectile_mid_bucket() {
    let mut own = reset();
    own.status = kirby_assist_core::fighters::native_states::fighter_status::GAMEWATCH_SPECIAL_LW_WAIT;
    OBJECTS.with(|v| {
        let mut nearer = Box::new(game_reader::Object::new(0x10000003));
        nearer.team = 2;
        nearer.position[0] = 21.;
        nearer.velocity[0] = -5.;
        v.borrow_mut().push(nearer);
    });
    projectile(|_| {});
    let (_, _, threat) = unsafe {
        reflect::observe(
            &frame::FrameReads,
            &mut *own,
            1,
            28,
            Some(config()),
            Some(&tracked_shot()),
            true,
        )
    }
    .unwrap();
    assert_eq!(threat.unwrap().id, 0x10000002);
}

#[test]
fn tracked_projectile_loss_reuse_or_team_transfer_never_selects_another_source() {
    use kirby_assist_core::fighters::game_and_watch::ProjectileKey;
    for scenario in 0..5 {
        let mut own = reset();
        projectile(|p| match scenario {
            0 => p.active = false,
            1 => p.generation += 1,
            2 => p.team = own.team,
            3 => p.attacks = false,
            _ => p.geometry.reflectable = 0,
        });
        projectile(|p| p.id += 1);
        let mut targets = kirby_assist_core::fighters::game_and_watch::ReflectionTargets::default();
        targets.tracked = Some(ProjectileKey { id: 0x10000002, generation: 1 });
        let threat = unsafe {
            reflect::observe(&frame::FrameReads, &mut *own, 1, 28, Some(config()),
                Some(&targets), true)
        }.unwrap().2;
        assert!(threat.is_none(), "scenario {scenario}: {threat:?}");
    }
}

#[test]
fn tracked_target_survives_incomplete_competitors_with_bounded_geometry() {
    use kirby_assist_core::fighters::game_and_watch::ProjectileKey;
    for scenario in 0..4 {
        let mut own = reset();
        projectile(|_| {});
        projectile(|p| {
            p.id += 1;
            match scenario {
                0 => p.geometry.x = f32::NAN,
                1 => p.velocity[0] = f32::NAN,
                2 => p.geometry.reflectable = 2,
                _ => {},
            }
        });
        if scenario == 3 { projectile(|p| p.id += 2); }
        let mut targets = kirby_assist_core::fighters::game_and_watch::ReflectionTargets::default();
        targets.tracked = Some(ProjectileKey { id: 0x10000002, generation: 1 });
        let threat = unsafe {
            reflect::observe(&frame::FrameReads, &mut *own, 1, 28, Some(config()),
                Some(&targets), true)
        }.unwrap().2;
        assert_eq!(threat.unwrap().id, 0x10000002, "scenario {scenario}");
        assert!(GEOMETRY.with(Cell::get) <= 16);
    }
}

#[test]
fn incomplete_reflection_without_verified_contact_is_missing_not_safe() {
    for scenario in 0..5 {
        let mut own = reset();
        projectile(|p| {
            p.position[0] = 500.;
            match scenario {
                0 => p.geometry.x = f32::NAN,
                1 => p.velocity[0] = f32::NAN,
                2 => p.geometry.reflectable = 2,
                _ => {},
            }
        });
        if scenario == 3 {
            MISSING_GEOMETRY.with(|v| v.set(0x10000002));
        } else if scenario == 4 {
            STALE_ACCESSOR.with(|v| v.set(0x10000002));
        }
        assert!(unsafe { reflect::observe(&frame::FrameReads, &mut *own, 1, 28,
            Some(config()), None, true) }.is_none(), "scenario {scenario}");
    }
    let mut own = reset();
    projectile(|p| p.position[0] = 500.);
    assert!(unsafe { reflect::observe(&frame::FrameReads, &mut *own, 1, 28,
        Some(config()), None, true) }.unwrap().2.is_none());
}

#[test]
fn hostile_projectile_geometry_can_replace_melee_without_owner_identity() {
    for x in [4., 41.] {
        let mut own = reset();
        counter_enemy(|_| {});
        projectile(|p| {
            p.owner = u64::MAX;
            p.position[0] = x;
            p.geometry.power = 10.;
        });
        let threat = unsafe {
            counter::observe(
                &frame::FrameReads,
                &mut *own,
                1,
                kirby_assist_core::fighters::fighter_kinds::LUCINA,
                Some(counter_config()),
                true,
            )
        }
        .unwrap()
        .2;
        assert_eq!(threat.unwrap().id, if x == 4. { 0x10000002 } else { 7 });
    }
}

#[test]
fn frozen_geometry_remains_observable_and_invalid_clocks_do_not_erase_valid_counter_contact() {
    for scenario in 0..4 {
        let mut own = reset();
        counter_enemy(|_| {});
        counter_enemy(|e| {
            e.id = 8;
            e.position[0] = if scenario == 3 { 100. } else { 4. };
            e.velocity[0] = -100.;
            match scenario {
                0 | 3 => e.stopped = true,
                1 => e.motion = 0,
                _ => e.frame = f32::NAN,
            }
        });
        let threat = unsafe {
            counter::observe(
                &frame::FrameReads,
                &mut *own,
                1,
                kirby_assist_core::fighters::fighter_kinds::LUCINA,
                Some(counter_config()),
                true,
            )
        }
        .unwrap()
        .2;
        assert_eq!(
            threat.map(|t| t.id),
            match scenario {
                0 => Some(8),
                _ => Some(7),
            },
            "scenario {scenario}"
        );
    }
}

#[test]
fn stale_competitors_preserve_known_counter_and_reflection() {
    for missing in [false, true] {
        let mut own = reset();
        counter_enemy(|_| {});
        counter_enemy(|e| e.id = 8);
        if missing {
            MISSING_GEOMETRY.with(|v| v.set(8));
        } else {
            STALE_ACCESSOR.with(|v| v.set(8));
        }
        assert_eq!(
            unsafe {
                counter::observe(
                    &frame::FrameReads,
                    &mut *own,
                    1,
                    kirby_assist_core::fighters::fighter_kinds::LUCINA,
                    Some(counter_config()),
                    true,
                )
            }
            .unwrap()
            .2
            .unwrap()
            .id,
            7
        );

        let mut own = reset();
        projectile(|_| {});
        projectile(|p| p.id += 1);
        if missing {
            MISSING_GEOMETRY.with(|v| v.set(0x10000003));
        } else {
            STALE_ACCESSOR.with(|v| v.set(0x10000003));
        }
        assert_eq!(unsafe {
            reflect::observe(
                &frame::FrameReads,
                &mut *own,
                1,
                28,
                Some(config()),
                None,
                true,
            )
        }
        .unwrap()
        .2
        .unwrap().id, 0x10000002);
    }
}

#[test]
fn shared_conversion_refreshes_current_pose_and_rejects_oversized_radius() {
    let mut own = reset();
    own.geometry.x = 4.;
    own.geometry.x2 = 8.;
    let first = unsafe { hitboxes::world_geometry(&mut *own, own.geometry, 1., [0.; 2]) }.unwrap();
    own.scale = 0.5;
    own.facing = -1.;
    own.position = [2., 3., 4.];
    let changed = unsafe { hitboxes::world_geometry(&mut *own, own.geometry, 0.5, [0.; 2]) }.unwrap();
    assert_eq!(first.start, [4., 8., 0.]);
    assert_eq!(changed.start, [0., 7., 4.]);
    assert_eq!(changed.end, [-2., 3., 4.]);
    assert_eq!(changed.radius, 0.5);
    own.geometry.size = 101.;
    assert!(unsafe { hitboxes::world_geometry(&mut *own, own.geometry, 1., [0.; 2]) }.is_none());
}

#[test]
fn attached_pikmin_and_luma_never_trigger_bucket_but_incoming_reflectable_pikmin_can() {
    for (kind, status, allowed) in [
        (
            kirby_assist_core::shared::observations::battle_objects::WEAPON_KIND_PIKMIN_PIKMIN,
            kirby_assist_core::fighters::native_states::status::LANDING_LIGHT,
            false,
        ),
        (
            kirby_assist_core::shared::observations::battle_objects::WEAPON_KIND_PIKMIN_PIKMIN,
            kirby_assist_core::fighters::native_states::status::LANDING_ATTACK_AIR,
            false,
        ),
        (
            kirby_assist_core::shared::observations::battle_objects::WEAPON_KIND_PIKMIN_PIKMIN,
            kirby_assist_core::fighters::native_states::status::LANDING_FALL_SPECIAL,
            false,
        ),
        (
            kirby_assist_core::shared::observations::battle_objects::WEAPON_KIND_ROSETTA_TICO,
            kirby_assist_core::fighters::native_states::status::SQUAT_RV,
            false,
        ),
        (
            kirby_assist_core::shared::observations::battle_objects::WEAPON_KIND_PIKMIN_PIKMIN,
            kirby_assist_core::fighters::native_states::status::SQUAT_RV,
            true,
        ),
    ] {
        let mut own = reset();
        projectile(|p| {
            p.kind = kind;
            p.status = status;
        });
        let (_, _, threat) = unsafe {
            reflect::observe(
                &frame::FrameReads,
                &mut *own,
                1,
                28,
                Some(config()),
                None,
                true,
            )
        }
        .unwrap();
        assert_eq!(
            threat.is_some(),
            allowed,
            "kind {kind:#x} status {status:#x}"
        );
    }
}

#[test]
fn airborne_reflection_skips_unreachable_rear_shot_before_ranking() {
    use kirby_assist_core::fighters::native_states::{situation, status};
    let mut own = reset();
    own.situation = situation::AIR;
    own.status = status::FALL;
    projectile(|p| { p.position[0] = -15.; p.velocity[0] = 5.; });
    projectile(|p| { p.id = 0x10000003; p.position[0] = 25.; });
    let (_, _, threat) = unsafe {
        reflect::observe(&frame::FrameReads, &mut *own, 1, 28, Some(config()), None, true)
    }.unwrap();
    assert_eq!(threat.unwrap().id, 0x10000003);
}

#[test]
fn attempted_projectile_does_not_hide_a_second_shot_or_a_new_generation() {
    use kirby_assist_core::fighters::game_and_watch::Reflector;
    let mut own = reset();
    projectile(|p| p.position[0] = 15.);
    projectile(|p| { p.id += 1; p.position[0] = 25.; });
    let mut observe = |targets| unsafe {
        reflect::observe(&frame::FrameReads, &mut *own, 1, 28, Some(config()), targets, true)
    }.unwrap();
    let (cfg, context, first) = observe(None);
    assert_eq!(first.unwrap().id, 0x10000002);
    let mut policy = Reflector::new();
    assert_ne!(policy.sample(true, Some(cfg), context, first).requested, 0);
    policy.mapped(1);
    policy.cancel();
    let targets = policy.targets();
    assert_eq!(observe(Some(&targets)).2.unwrap().id, 0x10000003);
    OBJECTS.with(|objects| objects.borrow_mut()[0].generation += 1);
    assert_eq!(observe(Some(&targets)).2.unwrap().id, 0x10000002);
}
