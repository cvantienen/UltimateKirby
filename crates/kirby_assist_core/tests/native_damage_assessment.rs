//! Compile the production read-only damage adapter against copied native facts.
#![allow(dead_code)]
mod game_reader {
    pub type Handle = *mut Object;
    use std::cell::Cell;
    pub struct Object {
        pub position: [f32; 2],
        pub launch: [f32; 2],
        pub hitstun: f32,
    }
    pub struct Vector3 {
        pub x: f32,
        pub y: f32,
        pub z: f32,
    }
    thread_local! {
        pub static QUERIES: Cell<usize> = const { Cell::new(0) };
        pub static PHYSICS_READS: Cell<usize> = const { Cell::new(0) };
    }
    pub unsafe fn pos_z(_: *mut Object) -> f32 {
        0.
    }
    pub unsafe fn check_dead_area(p: &Vector3) -> i32 {
        QUERIES.with(|n| n.set(n.get() + 1));
        if p.y >= 180. {
            0
        } else if p.y <= -140. {
            1
        } else if p.x <= -240. {
            2
        } else if p.x >= 240. {
            3
        } else {
            -1
        }
    }
    pub unsafe fn param_float(_: *mut Object, parent: u64, child: u64) -> f32 {
        PHYSICS_READS.with(|n| n.set(n.get() + 1));
        assert_eq!(child, 0);
        match parent {
            0xba18057d9 => 0.08,
            0x12ec5626fe => 1.6,
            0x1a58828323 => 0.06,
            0x1d71e21b0b => 1.2,
            _ => panic!("unverified native parameter"),
        }
    }
    pub unsafe fn work_float(o: *mut Object, key: i32) -> f32 {
        PHYSICS_READS.with(|n| n.set(n.get() + 1));
        assert_eq!(key, 0x13);
        (*o).hitstun
    }
}
#[path = "."]
mod live {
    pub mod native_params {
        pub const PARAM_AIR_ACCEL_Y: u64 = 0xba18057d9;
        pub const PARAM_AIR_SPEED_Y_STABLE: u64 = 0x12ec5626fe;
        pub const PARAM_DAMAGE_FLY_TOP_GRAVITY: u64 = 0x1a58828323;
        pub const PARAM_DAMAGE_FLY_TOP_TERMINAL_SPEED: u64 = 0x1d71e21b0b;
    }
    pub mod frame {
        use crate::game_reader::Object;
        pub struct FrameReads;
        impl FrameReads {
            pub unsafe fn air_physics(&self, o: *mut Object, steep: bool) -> Option<kirby_assist_core::shared::observations::gameplay::AirPhysics> {
                use super::native_params::*;
                let (gravity, terminal) = if steep {
                    (PARAM_DAMAGE_FLY_TOP_GRAVITY, PARAM_DAMAGE_FLY_TOP_TERMINAL_SPEED)
                } else {
                    (PARAM_AIR_ACCEL_Y, PARAM_AIR_SPEED_Y_STABLE)
                };
                kirby_assist_core::shared::observations::gameplay::AirPhysics::new(
                    crate::game_reader::param_float(o, gravity, 0),
                    crate::game_reader::param_float(o, terminal, 0),
                )
            }
            pub unsafe fn pos_x(&self, o: *mut Object) -> f32 {
                (*o).position[0]
            }
            pub unsafe fn pos_y(&self, o: *mut Object) -> f32 {
                (*o).position[1]
            }
            pub unsafe fn damage_launch(&self, o: *mut Object) -> [f32; 2] {
                crate::game_reader::PHYSICS_READS.with(|n| n.set(n.get() + 1));
                (*o).launch
            }
        }
    }
    #[path = "../../kirby_assist/src/reader_client/adapters/damage.rs"]
    mod damage;
    use crate::game_reader::{Object, QUERIES};
    use kirby_assist_core::assistance::survival::combat_assist::SdiContext;
    fn hit(object: u32, remaining: u64) -> SdiContext {
        SdiContext { object, remaining, damage_stop: true, damage_percent: 0., input_delay: 0., outward: 1. }
    }
    fn object() -> Object {
        Object {
            position: [0.; 2],
            launch: [4., 1.],
            hitstun: 55.,
        }
    }
    fn count() -> usize {
        QUERIES.with(|n| n.get())
    }
    #[test]
    fn hit_bounds_are_reused_for_polls_and_refreshed_after_sdi_before_final_di() {
        let mut o = object();
        let (mut cache, _, t) =
            unsafe { damage::observe(&frame::FrameReads, &mut o, hit(1, 12), None, true) };
        let first_queries = count();
        assert!(first_queries > 0 && first_queries <= 90);
        assert!(t.unwrap().valid());
        for remaining in [12, 12, 11, 10, 8, 4] {
            let result = unsafe {
                damage::observe(&frame::FrameReads, &mut o, hit(1, remaining), cache, true)
            };
            cache = result.0;
            assert_eq!(count(), first_queries);
        }
        o.position = [10., 5.];
        let (cache, _, t) =
            unsafe { damage::observe(&frame::FrameReads, &mut o, hit(1, 3), cache, true) };
        assert_eq!(t.unwrap().position, [10., 5.]);
        assert!(count() > first_queries);
        let final_queries = count();
        let (cache, _, _) =
            unsafe { damage::observe(&frame::FrameReads, &mut o, hit(1, 0), cache, true) };
        assert_eq!(count(), final_queries);
        assert_eq!(
            unsafe { damage::observe(&frame::FrameReads, &mut o, SdiContext { damage_stop: false, ..hit(1, 0) }, cache, true) },
            (None, None, None)
        );
    }
    #[test]
    fn sdi_only_context_reuses_bounds_without_launch_or_physics_reads() {
        let mut o = object();
        o.hitstun = f32::NAN;
        o.launch = [f32::NAN; 2];
        let (cache, safety, trajectory) =
            unsafe { damage::observe(&frame::FrameReads, &mut o, hit(1, 12), None, false) };
        assert!(trajectory.is_none());
        assert!(safety.is_some());
        let mut sdi = kirby_assist_core::assistance::survival::combat_assist::SdiState::default();
        let context = kirby_assist_core::assistance::survival::combat_assist::SdiContext {
            object: 1,
            damage_stop: true,
            damage_percent: 60.0,
            remaining: 12,
            input_delay: 0.0,
            outward: 1.0,
        };
        assert!(sdi
            .sample_exclusive_with_previous(true, context, safety, [0.; 2])
            .is_some());
        assert!(sdi
            .sample_exclusive_with_previous(
                true,
                kirby_assist_core::assistance::survival::combat_assist::SdiContext {
                    damage_percent: 165.0,
                    ..context
                },
                safety,
                [0.; 2]
            )
            .is_some());
        let queries = count();
        o.position = [10., 5.];
        let (_, safety, trajectory) =
            unsafe { damage::observe(&frame::FrameReads, &mut o, hit(1, 11), cache, false) };
        assert_eq!(safety.unwrap().0, o.position);
        assert!(trajectory.is_none());
        assert_eq!(count(), queries);
        crate::game_reader::PHYSICS_READS.with(|n| assert_eq!(n.get(), 0));
    }
    #[test]
    fn invalid_reaction_window_cannot_publish_a_live_damage_trajectory() {
        let mut o = object();
        for hitstun in [f32::NAN, f32::INFINITY, 0., -1., 241.] {
            o.hitstun = hitstun;
            let (_, _, trajectory) =
                unsafe { damage::observe(&frame::FrameReads, &mut o, hit(1, 3), None, true) };
            assert!(trajectory.is_none());
        }
    }
    #[test]
    fn new_victims_and_increased_hitstop_cannot_inherit_an_earlier_hits_geometry() {
        let mut o = object();
        let (cache, _, _) =
            unsafe { damage::observe(&frame::FrameReads, &mut o, hit(1, 8), None, true) };
        let initial = count();
        let (cache, _, _) =
            unsafe { damage::observe(&frame::FrameReads, &mut o, hit(2, 8), cache, true) };
        assert!(count() > initial);
        let next = count();
        unsafe { damage::observe(&frame::FrameReads, &mut o, hit(2, 12), cache, true) };
        assert!(count() > next);
    }
    #[test]
    fn upward_top_launch_uses_native_damage_fly_top_physics_and_unknown_geometry_fails_closed() {
        let mut o = object();
        o.launch = [0., 5.];
        let (_, _, t) =
            unsafe { damage::observe(&frame::FrameReads, &mut o, hit(1, 3), None, true) };
        let t = t.unwrap();
        assert_eq!(t.gravity, 0.06);
        assert_eq!(t.fall_speed, 1.2);
        o.launch = [4., 1.];
        let (_, _, t) =
            unsafe { damage::observe(&frame::FrameReads, &mut o, hit(1, 3), None, true) };
        let t = t.unwrap();
        assert_eq!(t.gravity, 0.08);
        assert_eq!(t.fall_speed, 1.6);
        o.position = [f32::NAN, 0.];
        assert!(
            unsafe { damage::observe(&frame::FrameReads, &mut o, hit(1, 3), None, true) }
                .2
                .is_none()
        );
    }
}
