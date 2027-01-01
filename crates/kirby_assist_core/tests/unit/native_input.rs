use crate as core_api;
#[path = "mapper_model.rs"]
mod mapper_model;
use mapper_model::{mapped_automatic_actions, mapped_attack_hold, mapped_literal_buttons};
use super::controller_route::*;
use super::*;

include!("../support/controller_route.rs");

#[test]
fn route_rejects_each_unreadable_link_and_offset_overflow() {
    for rejected in 0..5 {
        let mut reads = 0;
        assert_eq!(super::controller_route::controller_index(0x10000, |_, bytes| {
            if reads == rejected { return false; }
            reads += 1;
            bytes.copy_from_slice(&0x10000usize.to_le_bytes());
            true
        }), None);
        assert_eq!(reads, rejected);
    }
    assert_eq!(super::controller_route::controller_index(usize::MAX - 7, |_, _| panic!()), None);
}

#[test]
fn scene_menu_hid_conversion_preserves_navigation_without_changing_assist_conversion() {
    let hid =
        crate::live_input::HID_L | crate::live_input::HID_MINUS | (1 << 5) | (1 << 12) | (1 << 15);
    assert_eq!(
        menu_mapper_buttons(hid),
        MAPPER_L | MAPPER_MINUS | (1 << 17) | MAPPER_DPAD_LEFT | MAPPER_DPAD_DOWN
    );
    assert_eq!(mapper_buttons(hid), MAPPER_L);
    assert_eq!(menu_mapper_buttons(1 << 14), MAPPER_DPAD_RIGHT);
    assert_eq!(menu_mapper_buttons(1 << 13), MAPPER_DPAD_UP);
    assert_eq!(menu_mapper_buttons(1 << 63), 0);
}

#[test]
fn custom_reservations_precede_grab_aliasing() {
    let layout = ControlLayout::Default;
    assert_eq!(layout.policy_buttons(MAPPER_Y), MAPPER_R);
    assert_eq!(layout.policy_buttons(MAPPER_X | MAPPER_ZL), MAPPER_X | MAPPER_ZL);
    assert_eq!(layout.unreserved_buttons(MAPPER_Y | MAPPER_X, MAPPER_Y), MAPPER_X);
    assert_eq!(menu_button_reservation(true, MAPPER_Y, 0), MAPPER_Y);
}

#[test]
fn grab_sources_are_independent_and_never_jump() {
    let layout = ControlLayout::Default;
    for grab in [MAPPER_R, MAPPER_Y] {
        assert_eq!(layout.policy_buttons(grab), MAPPER_R);
        assert_eq!(grab & SEQUENCE_JUMP_BUTTONS, 0);
        assert_ne!(mapped_literal_buttons(0, grab) & MAPPED_CATCH, 0);
        assert_eq!(layout.unreserved_buttons(MAPPER_Y | MAPPER_R, grab), SEQUENCE_GRAB_BUTTONS ^ grab);
    }
}

#[test]
fn player_one_follows_its_physical_controller_across_mapper_slots() {
    for mapper in 0..MAPPER_SLOT_COUNT {
        assert_eq!(selected_controller_mapper(0, 0, mapper), Some(mapper));
        assert_eq!(selected_controller_mapper(0, 1, mapper), None);
    }
    assert_eq!(selected_controller_mapper(3, 3, 0), Some(0));
    assert_eq!(selected_controller_mapper(0, HANDHELD_NPAD_ID, 5), Some(5));
    assert_eq!(selected_controller_mapper(1, HANDHELD_NPAD_ID, 0), None);
    assert_eq!(selected_controller_mapper(0, 0x10, 0), None);
    for invalid in [-1, 8, i32::MAX] {
        assert_eq!(selected_controller_mapper(0, 0, invalid), None);
    }
    assert_eq!(selected_controller_mapper(8, 8, 0), None);
}

#[test]
fn missing_or_sentinel_controller_chain_does_not_dereference_invalid_addresses() {
    let pointer_size = std::mem::size_of::<usize>();
    for address in [
        0usize,
        1,
        pointer_size,
        MINIMUM_NATIVE_POINTER_ADDRESS - pointer_size,
        MINIMUM_NATIVE_POINTER_ADDRESS + 1,
    ] {
        assert_eq!(unsafe { controller_index(address as *const u8) }, None);
    }
    let mut accessor = [0usize; 10];
    for address in [
        0usize,
        1,
        pointer_size,
        MINIMUM_NATIVE_POINTER_ADDRESS - pointer_size,
        MINIMUM_NATIVE_POINTER_ADDRESS + 1,
    ] {
        accessor[MODULE_ACCESSOR_CONTROL_MODULE_POINTER_OFFSET_BYTES / pointer_size] = address;
        assert_eq!(unsafe { controller_index(accessor.as_ptr().cast()) }, None);
    }
}

#[test]
fn routing_follows_ownership_chain_instead_of_control_plus_eight() {
    let mut accessor = [0usize; 10];
    let mut control = [0usize; 36];
    let mut first = [0usize; 12];
    let mut second = [0usize; 2];
    let mut input = [0usize; 2];
    let pointer_size = std::mem::size_of::<usize>();
    accessor[MODULE_ACCESSOR_CONTROL_MODULE_POINTER_OFFSET_BYTES / pointer_size] =
        control.as_mut_ptr() as usize;
    control[CONTROLLER_RECORD_INDEX_POINTER_OFFSET_BYTES / pointer_size] = 1234;
    control[CONTROL_MODULE_INPUT_CONTEXT_POINTER_OFFSET_BYTES / pointer_size] =
        first.as_mut_ptr() as usize;
    first[INPUT_CONTEXT_CONTROLLER_RECORD_POINTER_OFFSET_BYTES / pointer_size] =
        second.as_mut_ptr() as usize;
    second[INPUT_INDEX_FIELD_OFFSET_BYTES / pointer_size] = input.as_mut_ptr() as usize;
    input[INPUT_INDEX_FIELD_OFFSET_BYTES / pointer_size] = 3;
    unsafe {
        assert_eq!(controller_index(accessor.as_ptr().cast()), Some(3));
        input
            .as_mut_ptr()
            .add(INPUT_INDEX_FIELD_OFFSET_BYTES / pointer_size)
            .write(MAPPER_SLOT_COUNT as usize);
        assert_eq!(controller_index(accessor.as_ptr().cast()), None);
        input
            .as_mut_ptr()
            .add(INPUT_INDEX_FIELD_OFFSET_BYTES / pointer_size)
            .write(0);
        assert_eq!(controller_index(accessor.as_ptr().cast()), Some(0));
        let accessor_ptr = accessor.as_ptr().cast();
        for (allocation, offset) in [
            (
                accessor.as_mut_ptr(),
                MODULE_ACCESSOR_CONTROL_MODULE_POINTER_OFFSET_BYTES / pointer_size,
            ),
            (
                control.as_mut_ptr(),
                CONTROL_MODULE_INPUT_CONTEXT_POINTER_OFFSET_BYTES / pointer_size,
            ),
            (
                first.as_mut_ptr(),
                INPUT_CONTEXT_CONTROLLER_RECORD_POINTER_OFFSET_BYTES / pointer_size,
            ),
            (
                second.as_mut_ptr(),
                INPUT_INDEX_FIELD_OFFSET_BYTES / pointer_size,
            ),
        ] {
            let field = allocation.add(offset);
            let saved = field.read();
            field.write(0);
            assert_eq!(controller_index(accessor_ptr), None);
            field.write(saved);
        }
        assert_eq!(controller_index(std::ptr::null()), None);
    }
}

#[test]
fn mash_edges_alternate_with_physically_held_buttons_then_release() {
    let other = 1 << 8;
    let human = ButtonTrace {
        held: MAPPER_A | MAPPER_B | other,
        previous: MAPPER_A | MAPPER_B,
        pressed: other,
        released: 1 << 9,
    };
    let mut overlay = MapperButtonOverlay::default();
    let a = overlay.apply(human, HID_A, HID_A | HID_B);
    assert_eq!(a.held, MAPPER_A | other);
    let b = overlay.apply(human, HID_B, HID_A | HID_B);
    assert_eq!(b.held, MAPPER_B | other);
    assert_eq!(b.pressed, MAPPER_B | other);
    assert_eq!(b.released, MAPPER_A | (1 << 9));
    assert_eq!(b.previous, MAPPER_A);
    let restored = overlay.apply(human, 0, 0);
    assert_eq!(restored.held, human.held);
    assert_eq!(restored.pressed, MAPPER_A | other);
    assert_eq!(overlay.apply(human, 0, 0), human);
    overlay.reset();
    assert_eq!(overlay.apply(human, 0, 0), human);
}

#[test]
fn unheld_zr_gets_a_press_and_release_without_touching_other_buttons() {
    let mut overlay = MapperButtonOverlay::default();
    let human = ButtonTrace {
        held: MAPPER_A,
        previous: MAPPER_A,
        ..ButtonTrace::default()
    };
    let pressed = overlay.apply(human, HID_ZR, HID_ZR);
    assert_eq!(pressed.held, MAPPER_A | MAPPER_ZR);
    assert_eq!(pressed.pressed, MAPPER_ZR);
    let released = overlay.apply(human, 0, 0);
    assert_eq!(released.held, MAPPER_A);
    assert_eq!(released.released, MAPPER_ZR);
}

#[test]
fn cstick_flick_has_a_fresh_direction_edge_and_clean_release() {
    use crate::manual_controls::RIGHT_STICK_DIRECTIONS;
    for direction in [MAPPER_RIGHT_STICK_LEFT, MAPPER_RIGHT_STICK_RIGHT] {
        let mut overlay = MapperButtonOverlay::default();
        let flick = overlay.apply_raw(ButtonTrace::default(), direction, RIGHT_STICK_DIRECTIONS);
        assert_eq!(flick.held, direction);
        assert_eq!(flick.pressed, direction);
        let jump = overlay.apply_raw(
            ButtonTrace::default(),
            MAPPER_X | MAPPER_ZL,
            RIGHT_STICK_DIRECTIONS | MAPPER_X | MAPPER_ZL,
        );
        assert_eq!(jump.held & RIGHT_STICK_DIRECTIONS, 0);
        assert_eq!(jump.released & RIGHT_STICK_DIRECTIONS, direction);
        assert_eq!(jump.pressed & (MAPPER_X | MAPPER_ZL), MAPPER_X | MAPPER_ZL);
    }
}

#[test]
fn mapped_a_hold_survives_filtered_frames_without_touching_other_buttons() {
    let unrelated = MAPPED_SPECIAL | MAPPED_JUMP | MAPPED_GUARD | MAPPED_TAUNT_DOWN;
    let mut previous = 0;
    let mut press_edges = 0;
    for frame in 0..=60 {
        let requested = frame < 60;
        // Model a mapper that reports the trigger only on the first poll.
        let native = unrelated
            | if frame == 0 {
                MAPPED_ATTACK_HOLD_BITS
            } else {
                0
            };
        let mapped = mapped_attack_hold(native, requested);
        assert_eq!(
            mapped & MAPPED_ATTACK_HOLD_BITS,
            if requested {
                MAPPED_ATTACK_HOLD_BITS
            } else {
                0
            }
        );
        assert_eq!(mapped & !MAPPED_ATTACK_HOLD_BITS, unrelated);
        if mapped & MAPPED_ATTACK != 0 && previous & MAPPED_ATTACK == 0 {
            press_edges += 1;
        }
        previous = mapped;
    }
    assert_eq!(press_edges, 1);
    assert_eq!(mapped_attack_hold(0xffff, false), 0xffff);
}

#[test]
fn exclusive_reaction_packet_removes_unrequested_physical_actions() {
    let manual = MAPPED_ATTACK_HOLD_BITS | MAPPED_SPECIAL | MAPPED_JUMP | MAPPED_CATCH;
    let neutral = mapped_literal_buttons(mapped_automatic_actions(manual, 0), 0);
    assert_eq!(
        neutral & (MAPPED_ATTACK_HOLD_BITS | MAPPED_SPECIAL | MAPPED_JUMP | MAPPED_CATCH),
        0
    );
    let counter = mapped_literal_buttons(mapped_automatic_actions(manual, MAPPER_B), MAPPER_B);
    assert_eq!(counter & MAPPED_SPECIAL, MAPPED_SPECIAL);
    assert_eq!(
        counter & (MAPPED_ATTACK_HOLD_BITS | MAPPED_JUMP | MAPPED_CATCH),
        0
    );
}

#[test]
fn full_gameplay_ownership_covers_unused_raw_buttons() {
    assert_eq!(GAMEPLAY_BUTTONS & (MAPPER_MENU | crate::manual_controls::LEFT_STICK_DIRECTIONS), 0);
    for button in [MAPPER_A, MAPPER_B, MAPPER_X, MAPPER_Y, MAPPER_L, MAPPER_R, MAPPER_ZL, MAPPER_ZR] {
        assert_ne!(GAMEPLAY_BUTTONS & button, 0);
    }
}

#[test]
fn spacing_overlay_preserves_air_drift_and_ground_neutral_for_each_aim() {
    use crate::fighters::native_states::situation;
    use crate::manual_controls::ManualOverlay;

    for aim in [[1., 0.], [-1., 0.], [0., 1.], [0., -1.]] {
        let metadata = ProposalMetadata { right_stick: Some(aim), ..Default::default() };
        for ground in [false, true] {
            let drift = [-0.65, 0.];
            let pose = if ground { situation::GROUND } else { situation::AIR };
            let owner = Some(Owner::Spacing);
            let output = ControllerOutput {
                requested: MAPPER_A,
                owned: MAPPER_A | MAPPER_RIGHT_STICK_DIRECTIONS,
                stick: ground.then_some([0.; 2]),
                ..Default::default()
            };
            let raw = ManualOverlay::default().apply_for_owner(
                owner, ButtonTrace::default(), drift, 0, output,
            );
            assert_eq!(raw.stick, if ground { [0.; 2] } else { drift });
            assert_ne!(raw.buttons.held & MAPPER_A, 0);
            assert_eq!(metadata.cancel_right_stick(owner, output, pose, true), Some(aim));
        }
    }
}

#[test]
fn both_physical_jumps_pause_movement_assistance() {
    use crate::manual_controls::ManualTakeover;
    for jump in [MAPPER_X, MAPPER_ZL] {
        let mut manual = ManualTakeover::default();
        manual.sample(0, [0.; 4]);
        manual.sample(ControlLayout::Default.policy_buttons(jump), [0.; 4]);
        assert!(manual.movement_override(ControlLayout::Default.policy_buttons(jump)));
    }
}
