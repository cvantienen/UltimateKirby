//! Deterministic native snapshots, without a game process.
#![allow(dead_code)]

#[path = "../../../crates/game_reader/src/game_reader/memory.rs"]
mod memory;
#[path = "../../../crates/game_reader/src/game_reader/hurtboxes.rs"]
mod hurtboxes;
#[path = "../../../crates/game_reader/src/game_reader/grabs.rs"]
mod grabs;
#[path = "../../kirby_assist/src/reader_client/grab_forecast.rs"]
mod grab_forecast;
use grab_forecast::Forecast;

use hurtboxes::{Hurtbox, HurtboxSnapshot};
use kirby_assist_core::assistance::spot_dodge::GrabForecast::*;
use kirby_assist_core::shared::observations::projectile_geometry::{Body, BodyBounds, Hitbox, body_contact};

fn fighter() -> HurtboxSnapshot {
    let mut parts = [None; hurtboxes::CAPACITY];
    let arm = Hurtbox {
        part: 0, start: [2., 0., 0.], end: [0.; 3], radius: 1.,
        bone: 7, raw_status: 0, effective_status: 0,
    };
    parts[0] = Some(arm);
    parts[1] = Some(Hurtbox { part: 1, bone: 8, ..arm });
    parts[2] = Some(Hurtbox { part: 2, bone: 9, effective_status: 2, ..arm });
    HurtboxSnapshot { object: 1, whole_status: -1, global_status: 0, parts, count: 3, source_parts: 0 }
}

#[test]
fn transforms_both_endpoints_including_zero_and_scales_radius_once() {
    let body = fighter().body(2., |bone, [x, _, _]| {
        assert_ne!(bone, 9);
        [10. - x, if bone == 7 { 3. } else { 7. }, 2.]
    });
    let bounds = body.resolve([0.; 3], [50.; 3]).unwrap();
    assert_eq!(bounds, BodyBounds { origin: [9., 1., 2.], dimensions: [3., 8., 2.] });
    let hit = Hitbox { start: [15., 4., 2.], end: [15., 4., 2.], radius: 1., velocity: [-2., 0.] };
    assert_eq!(body_contact(hit, bounds.origin, [0.; 2], bounds.dimensions, 3., [None; 2]), Some(1.));
}

#[test]
fn partial_or_invulnerable_groups_cannot_become_fallback_hits() {
    let mut snapshot = fighter();
    let partial = snapshot.body(1., |bone, point| if bone == 7 { point } else { [f32::NAN; 3] });
    assert_eq!(partial, Body::Unknown);
    for part in snapshot.parts.iter_mut().flatten() { part.effective_status = 1; }
    let inactive = snapshot.body(1., |_, _| unreachable!());
    assert_eq!(inactive, Body::Inactive);
    for body in [partial, inactive] { assert!(body.resolve([0.; 3], [5.; 3]).is_none()); }
    assert!(Body::Unsupported.resolve([0.; 3], [5.; 3]).is_some());
}

#[test]
fn live_grab_uses_relative_speed_depth_and_ground_mask() {
    let mut snapshot = grabs::Snapshot { object: 2, count: 1, slots: [None; grabs::CAPACITY] };
    let defender = || Some((BodyBounds { origin: [0.; 3], dimensions: [2., 6., 1.] }, [1., 0.]));
    assert_eq!(snapshot.forecast([0.; 2], defender), NoContact);
    let grab = grabs::Grab {
        slot: 0, active: true, suppressed: false, bone: 1, target_status: 0,
        situation_mask: 1, geometry: Some(([9., 4., 0.], [7., 4., 0.], 1.)), source_collision: 0,
    };
    snapshot.slots[0] = Some(grab);
    assert_eq!(snapshot.forecast([-1., 0.], defender), Contact(2.));
    for miss in [
        grabs::Grab { situation_mask: 2, ..grab },
        grabs::Grab { suppressed: true, ..grab },
        grabs::Grab { geometry: Some(([0., 4., 6.], [1., 4., 6.], 1.)), ..grab },
    ] {
        snapshot.slots[0] = Some(miss);
        assert_eq!(snapshot.forecast([-1., 0.], defender), NoContact);
    }
}

#[test]
fn shared_reader_rejects_overflow_before_copying_and_checks_pointer_alignment() {
    use memory::ReadError::{InvalidLayout, Unreadable};
    let mut unexpected = |_: usize, _: &mut [u8]| panic!("invalid address reached the reader");
    assert_eq!(memory::bytes::<1>(usize::MAX, 1, &mut unexpected), Err(Unreadable));
    assert_eq!(memory::bytes::<8>(usize::MAX - 7, 0, &mut unexpected), Err(Unreadable));
    for (pointer, expected) in [(0usize, Err(InvalidLayout)), (0x10001, Err(InvalidLayout)), (0x10008, Ok(0x10008))] {
        let result = memory::pointer(0x10000, 16, &mut |address, bytes| {
            assert_eq!(address, 0x10010);
            bytes.copy_from_slice(&pointer.to_le_bytes());
            true
        });
        assert_eq!(result, expected);
    }
}
