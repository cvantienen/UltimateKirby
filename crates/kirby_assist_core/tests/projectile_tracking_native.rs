//! Compile the production read-only adapter and its real ABI prefix on the host.
#![allow(dead_code, unexpected_cfgs)]
#[path = "support/stable_objects.rs"]
mod stable_objects;
use stable_objects::StableObjects;
use std::cell::{Cell, RefCell};
#[path = "../../../crates/game_reader/src/game_reader/native.rs"]
mod abi;
thread_local! {
    static OBJECTS:RefCell<StableObjects<game_reader::Object>>=const{RefCell::new(Vec::new())};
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
    pub type Handle = *mut Object;
    pub fn object_pointer_aligned(object: *const Object) -> bool {
        !object.is_null() && object.is_aligned()
    }
    pub unsafe fn copy_attack_geometry(data: *const AttackGeometry) -> AttackGeometry {
        data.read()
    }
    pub use super::abi::{AttackGeometry, Vector3};
    use super::*;
    #[repr(C)]
    pub struct Object {
        pub header: u64,
        pub id: u32,
        pub kind: i32,
        pub status: i32,
        pub stopped: bool,
        pub facing: f32,
        pub position: [f32; 3],
        pub velocity: [f32; 2],
        pub team: u64,
        pub scale: f32,
        pub active: bool,
        pub attacks: bool,
        pub geometry: AttackGeometry,
    }
    impl Object {
        pub fn new(id: u32) -> Self {
            let mut geometry: AttackGeometry = unsafe { std::mem::zeroed() };
            geometry.y = 8.;
            geometry.size = 1.;
            geometry.situation = situation::ATTACK_GROUND_MASK
                | situation::ATTACK_AIR_MASK;
            geometry.reflectable = 1;
            geometry.target_category = 0x1f;
            geometry.target_part = 0x1f;
            geometry.shield = 1;
            geometry.properties_known = 1;
            Self {
                header: 0,
                id,
                kind: 0,
                status: status::WAIT,
                stopped: false,
                facing: 1.,
                position: [0.; 3],
                velocity: [0.; 2],
                team: 1,
                scale: 1.,
                active: true,
                attacks: true,
                geometry,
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
    pub unsafe fn scale(o: *mut Object) -> f32 {
        read();
        (*o).scale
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
        pub unsafe fn scale(&self, o: *mut game_reader::Object) -> f32 {
            game_reader::scale(o)
        }
        pub unsafe fn fighter_kind(&self, o: *mut game_reader::Object) -> i32 {
            read();
            (*o).kind
        }
        pub unsafe fn status_kind(&self, o: *mut game_reader::Object) -> i32 {
            read();
            (*o).status
        }
        pub unsafe fn is_stop(&self, o: *mut game_reader::Object) -> bool {
            read();
            (*o).stopped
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
    }
}
#[path = "../../kirby_assist/src/reader_client/adapters/hitboxes.rs"]
mod hitboxes;

use kirby_assist_core::fighters::native_states::{situation, status};
fn reset() -> Box<game_reader::Object> {
    OBJECTS.with(|v| v.borrow_mut().clear());
    READS.with(|v| v.set(0));
    GEOMETRY.with(|v| v.set(0));
    JOINTS.with(|v| v.set(0));
    STALE_ACCESSOR.with(|v| v.set(u32::MAX));
    MISSING_GEOMETRY.with(|v| v.set(u32::MAX));
    Box::new(game_reader::Object::new(1))
}
fn projectile(edit: impl FnOnce(&mut game_reader::Object)) {
    let mut p = Box::new(game_reader::Object::new(0x10000002));
    p.team = 2;
    p.position[0] = 41.;
    p.velocity[0] = -5.;
    edit(&mut p);
    OBJECTS.with(|v| v.borrow_mut().push(p));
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
    own.geometry.shape = 2;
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
            status::LANDING_LIGHT, Some(false)),
        (1, 0, 0, None),
    ] {
        OBJECTS.with(|v| v.borrow_mut().clear());
        projectile(|object| { object.id = id; object.kind = kind; object.status = status; });
        let key = kirby_assist_core::shared::observations::projectiles::ProjectileKey { id, generation: 1 };
        assert_eq!(unsafe { frame::FrameReads.projectile_information(key) }.map(|info| info.projectile()), expected);
    }
}

#[test]
fn damage_slots_respect_target_masks_shield_flag_and_fixed_radius() {
    use hitboxes::{AttackScan, DamageSlot};
    use situation::GROUND;
    let mut source = game_reader::Object::new(2);
    source.scale = 2.;
    source.geometry.power = 5.;
    let scan = |source: &mut game_reader::Object, guard| unsafe {
        AttackScan::new(source).next_damage(&frame::FrameReads, GROUND, [0.; 2], guard).unwrap()
    };
    assert!(matches!(scan(&mut source, true), DamageSlot::Hitbox { shape, shieldable: true } if shape.radius == 2.));
    source.geometry.no_scale = 1;
    source.geometry.shield = 0;
    assert!(matches!(scan(&mut source, true), DamageSlot::Miss));
    assert!(matches!(scan(&mut source, false), DamageSlot::Hitbox { shape, shieldable: false } if shape.radius == 1.));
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
fn shared_conversion_refreshes_current_pose_and_rejects_oversized_radius() {
    let mut own = reset();
    own.geometry.x = 4.;
    own.geometry.shape = 2;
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
fn native_shape_distinguishes_origin_capsules_from_spheres_and_boxes() {
    let mut own = reset();
    own.geometry.x = 5.;
    let mut data = own.geometry;
    let mut project = |data| unsafe { hitboxes::world_geometry(&mut *own, data, 1., [0.; 2]) };
    data.shape = 2;
    assert_eq!(project(data).unwrap().end, [0.; 3]);
    data.shape = 0;
    data.x2 = f32::NAN;
    let sphere = project(data).unwrap();
    assert_eq!(sphere.start, sphere.end);
    data.x2 = 1.;
    data.shape = 1;
    assert!(project(data).is_none());
}
