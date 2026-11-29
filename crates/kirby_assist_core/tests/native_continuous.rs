//! Exercise the production continuous sampler through the shared read-only host harness.
#![allow(dead_code, unused_imports)]
include!("native_telemetry.rs");
use sampler as telemetry;
#[path = "../../../src/live/continuous.rs"]
mod continuous_sampler;

fn reset_continuous() {
    reset();
    with_world(|w| {
        w.training = false;
        w.ready = false;
        w.enabled = false;
        w.human = false;
        w.forbid_training = true;
    });
    // Clear the process-global remembered projectile roster between cases.
    with_world(|w| w.continuous_ready = false);
    unsafe { continuous_sampler::observe(std::ptr::null_mut()) };
    with_world(|w| {
        w.continuous_ready = true;
        w.continuous_admissions = 0;
    });
}
fn observe_continuous() {
    std::thread::sleep(Duration::from_millis(20));
    let object = with_world(|w| w.actor.object());
    unsafe { continuous_sampler::observe(object) };
}
fn remember_continuous() {
    let object = with_world(|w| w.actor.object());
    unsafe { continuous_sampler::remember_attack(object) };
}

#[test]
fn continuous_unsubscribed_and_null_callbacks_do_not_read_native_state() {
    let _serial = SERIAL.lock().unwrap();
    reset_continuous();
    with_world(|w| w.continuous_ready = false);
    observe_continuous();
    remember_continuous();
    with_world(|w| w.continuous_ready = true);
    unsafe {
        continuous_sampler::observe(std::ptr::null_mut());
        continuous_sampler::remember_attack(std::ptr::null_mut());
    }
    with_world(|w| {
        assert_eq!(w.reads, 0);
        assert!(w.samples.is_empty());
    });
}

#[test]
fn continuous_rejects_invalid_callback_objects() {
    let _serial = SERIAL.lock().unwrap();
    for invalid in 0..4 {
        reset_continuous();
        with_world(|w| match invalid {
            0 => w.actor.id = 0x1000_0001,
            1 => w.actor.active = false,
            2 => w.null_accessor = true,
            _ => w.active_id = Some(2),
        });
        observe_continuous();
        with_world(|w| {
            assert_eq!(w.reads, 0);
            assert!(w.samples.is_empty());
        });
    }
    reset_continuous();
    let mut impostor = Box::new(Actor::new(1));
    unsafe { continuous_sampler::observe(impostor.object()) };
    with_world(|w| assert!(w.samples.is_empty()));
}

#[test]
fn continuous_copies_shared_fields_without_training_state_or_api() {
    let _serial = SERIAL.lock().unwrap();
    reset_continuous();
    with_world(|w| {
        w.actor.status = -7;
        w.actor.position = [10., -20., 30.];
        w.actor.stopped = true;
    });
    observe_continuous();
    let sample = base();
    assert_eq!(sample.object_id, 1);
    assert_eq!(
        sample.category,
        kirby_assist_core::battle_objects::OBJECT_CATEGORY_FIGHTER
    );
    assert_eq!(sample.kind, 6);
    assert_eq!(sample.values[0], Some(-7i64 as u64));
    assert_eq!(sample.values[1], Some(-2i64 as u64));
    assert_eq!(sample.values[2], Some(0));
    assert_eq!(sample.values[3], Some(0x123456789abcdef));
    for (index, expected) in [
        (4, 7.5),
        (5, 1.25),
        (6, 40.),
        (7, 10.),
        (8, -20.),
        (9, 30.),
        (10, -1.),
        (11, 2.),
        (12, 0.5),
        (13, -0.75),
        (19, 62.5),
    ] {
        assert_eq!(float(&sample, index), Some(expected));
    }
    assert_eq!(sample.values[16], Some(1));
    with_world(|w| {
        assert_eq!(w.samples.len(), 9);
        assert_eq!(
            w.samples.iter().map(|s| s.group).collect::<Vec<_>>(),
            (0..=8).collect::<Vec<_>>()
        );
        assert_eq!(w.revoked, 0);
        assert!(!w.training && !w.ready && !w.enabled && !w.human);
    });
}

#[test]
fn continuous_skips_unavailable_roster_and_invalid_entries() {
    let _serial = SERIAL.lock().unwrap();
    for invalid in 0..4 {
        reset_continuous();
        with_world(|w| match invalid {
            0 => w.roster = None,
            1 => w.roster.as_mut().unwrap()[0] = Some(2),
            2 => w.roster.as_mut().unwrap()[0] = None,
            _ => {
                w.roster.as_mut().unwrap()[0] = Some(2);
                w.active_id = Some(2);
            }
        });
        observe_continuous();
        with_world(|w| {
            assert_eq!(w.reads, 0);
            assert!(w.samples.is_empty());
            assert_eq!(w.revoked, 0);
        });
    }
    reset_continuous();
    with_world(|w| {
        let ids = w.roster.as_mut().unwrap();
        ids[0] = Some(2);
        ids[1] = Some(1);
    });
    observe_continuous();
    with_world(|w| {
        assert_eq!(w.samples.len(), 9);
        assert!(w.samples.iter().all(|s| s.object_id == 1));
    });
}

#[test]
fn continuous_omits_nonfinite_copied_fields() {
    let _serial = SERIAL.lock().unwrap();
    reset_continuous();
    with_world(|w| {
        w.actor.frame = f32::NAN;
        w.actor.position = [f32::INFINITY, f32::NEG_INFINITY, f32::NAN];
        w.actor.velocity = [f32::INFINITY, f32::NEG_INFINITY];
    });
    observe_continuous();
    let sample = base();
    for index in [4, 7, 8, 9, 12, 13] {
        assert_eq!(sample.values[index], None);
    }
}

#[test]
fn continuous_rechecks_admission_session_and_object_before_publication() {
    let _serial = SERIAL.lock().unwrap();
    for invalid in 0..3 {
        reset_continuous();
        with_world(|w| match invalid {
            0 => w.continuous_admissions_left = Some(2),
            1 => w.continuous_change_session_after = Some(3),
            _ => w.invalidate_after_reads = Some(10),
        });
        observe_continuous();
        with_world(|w| {
            assert!(w.reads > 0);
            assert!(w.samples.is_empty());
        });
    }
}

#[test]
fn continuous_skips_remembered_projectiles_that_are_no_longer_active() {
    let _serial = SERIAL.lock().unwrap();
    for category in [
        kirby_assist_core::battle_objects::OBJECT_CATEGORY_WEAPON,
        kirby_assist_core::battle_objects::OBJECT_CATEGORY_ITEM,
    ] {
        reset_continuous();
        let projectile = (category << 28) | 1;
        with_world(|w| {
            w.actor.id = projectile;
            w.actor.attack = true;
        });
        remember_continuous();
        remember_continuous();
        // The single-actor harness cannot keep a fighter and projectile active together.
        with_world(|w| {
            w.actor.id = 1;
            w.roster.as_mut().unwrap()[0] = Some(projectile);
        });
        observe_continuous();
        with_world(|w| assert!(w.samples.is_empty()));
        with_world(|w| {
            w.actor.id = 1;
            w.roster.as_mut().unwrap()[0] = Some(1);
            w.continuous_session += 1;
        });
        observe_continuous();
        with_world(|w| {
            assert_eq!(w.samples.len(), 9);
            assert!(w.samples.iter().all(|s| s.object_id == 1));
        });
    }
}

#[test]
fn continuous_throttle_skips_collection_until_next_interval() {
    let _serial = SERIAL.lock().unwrap();
    reset_continuous();
    observe_continuous();
    let reads = with_world(|w| {
        assert_eq!(w.samples.len(), 9);
        w.reads
    });
    let object = with_world(|w| w.actor.object());
    unsafe { continuous_sampler::observe(object) };
    with_world(|w| {
        assert_eq!(w.samples.len(), 9);
        assert_eq!(w.reads, reads);
    });
    observe_continuous();
    with_world(|w| {
        assert_eq!(w.samples.len(), 18);
        assert!(w.reads > reads);
    });
}

#[test]
fn continuous_discovers_projectile_geometry_and_forgets_it_on_session_change() {
    let _serial = SERIAL.lock().unwrap();
    reset_continuous();
    observe_continuous();
    let (fighter_work, fighter_flags) = with_world(|w| {
        let baseline = (w.work_reads.clone(), w.flag_reads.clone());
        w.work_reads.clear();
        w.flag_reads.clear();
        w.samples.clear();
        baseline
    });
    let projectile_id = 0x1000_0002;
    let object = with_world(|w| {
        let mut projectile = Box::new(Actor::new(projectile_id));
        projectile.attack = true;
        let object = projectile.object();
        w.projectile = Some(projectile);
        object
    });
    unsafe {
        continuous_sampler::remember_attack(object);
        continuous_sampler::remember_attack(object);
    }
    observe_continuous();
    with_world(|w| {
        assert_eq!(w.samples.len(), 18);
        for id in [1, projectile_id] {
            assert_eq!(
                w.samples
                    .iter()
                    .filter(|s| s.object_id == id)
                    .map(|s| s.group)
                    .collect::<Vec<_>>(),
                (0..=8).collect::<Vec<_>>()
            );
        }
        let projectile = w
            .samples
            .iter()
            .find(|s| s.object_id == projectile_id && s.group == 0)
            .unwrap();
        assert_eq!(
            projectile.category,
            kirby_assist_core::battle_objects::OBJECT_CATEGORY_WEAPON
        );
        for index in [
            17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 31, 40, 41, 42, 43, 45, 46, 47, 48, 49, 50,
            51,
        ] {
            assert_eq!(projectile.values[index], None);
        }
        let geometry = w
            .samples
            .iter()
            .find(|s| s.object_id == projectile_id && s.group == 1)
            .unwrap();
        assert_eq!(float(geometry, 9), Some(12.));
        assert_eq!(w.work_reads, fighter_work);
        assert_eq!(w.flag_reads, fighter_flags);
        w.continuous_session += 1;
        w.samples.clear();
    });
    observe_continuous();
    with_world(|w| {
        assert_eq!(w.samples.len(), 9);
        assert!(w.samples.iter().all(|s| s.object_id == 1));
        assert!(w.projectile.as_ref().unwrap().active);
    });
}
