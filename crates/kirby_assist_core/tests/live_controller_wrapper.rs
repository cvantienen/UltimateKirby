//! Verify the production wrapper reader against the pinned controller offset.
#![allow(dead_code)]
use std::ffi::c_void;

use kirby_assist_core::shared::native_input::ButtonTrace;

use kirby_assist_core::shared::native_input::HANDHELD_NPAD_ID;

#[path = "../../../src/live/controller.rs"]
mod controller;

#[repr(C)]
struct Wrapper {
    prefix: [u8; 0x10],
    controller: *mut controller::Controller,
}

#[test]
fn native_entrypoints_preserve_callback_exclusion() {
    let live = include_str!("../../../src/live.rs");
    let map = live.split("unsafe fn map_controls(").nth(1).unwrap()
        .split("unsafe fn observe_commands(").next().unwrap();
    assert!(map.find("CallbackGuard::acquire(&MAPPING_CALLBACK)").unwrap()
        < map.find("original!()").unwrap());
    assert!(map.find("CallbackGuard::acquire(&MAPPING_CALLBACK)").unwrap()
        < map.find("COMMAND_CALLBACK.load(Ordering::Acquire)").unwrap());
    let commands = live.split("unsafe fn observe_commands(").nth(1).unwrap()
        .split("unsafe fn observe_master_presence(").next().unwrap();
    assert!(commands.find("CallbackGuard::acquire(&COMMAND_CALLBACK)").unwrap()
        < commands.find("original!()").unwrap());
    assert!(commands.find("MAPPING_CALLBACK.load(Ordering::Acquire)").unwrap()
        < commands.find("observe_master_presence(").unwrap());
    assert!(commands.find("game::module_accessor(object_id) != object").unwrap()
        < commands.find("observe_master_presence(").unwrap());
    let observe = include_str!("../../../src/live/observation.rs");
    let entry = observe.split("pub(super) unsafe fn observe_fighter(").nth(1).unwrap();
    assert!(entry.find("FighterObservationGuard::acquire()").unwrap()
        < entry.find("admit_fighter_observation(").unwrap());
}

#[test]
fn native_mapped_adapter_applies_owned_packet_without_changing_axis_layout() {
    use kirby_assist_core::shared::native_input::*;
    let mut mapped = controller::MappedInputs {
        buttons: MAPPED_ATTACK_HOLD_BITS | MAPPED_SPECIAL | MAPPED_GUARD_HOLD,
        left_x: 127,
        left_y: -127,
        right_x: -99,
        right_y: 88,
    };
    controller::apply_output_adjustments(&mut mapped, &MapperOutputAdjustments {
        left_stick: Some([-0.5, 0.25]),
        right_stick: Some([0.; 2]),
        literal_request: Some(MAPPER_R),
        ..Default::default()
    });
    assert_eq!(mapped.buttons, MAPPED_CATCH | MAPPED_GUARD | MAPPED_GUARD_HOLD);
    assert_eq!([mapped.left_x, mapped.left_y, mapped.right_x, mapped.right_y], [-63, 31, 0, 0]);
}

#[test]
fn nested_callback_cannot_reacquire_or_release_the_outer_lease() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let busy = AtomicBool::new(false);
    let outer = controller::CallbackGuard::acquire(&busy).unwrap();
    assert!(controller::CallbackGuard::acquire(&busy).is_none());
    assert!(busy.load(Ordering::Acquire));
    drop(outer);
    assert!(controller::CallbackGuard::acquire(&busy).is_some());
    assert!(!busy.load(Ordering::Acquire));
}

#[test]
fn reads_the_controller_pointer_without_modifying_the_wrapper() {
    let mut sentinel = 0u8;
    let expected = (&mut sentinel as *mut u8).cast::<controller::Controller>();
    let mut wrapper = Wrapper {
        prefix: [0xa5; 0x10],
        controller: expected,
    };
    let actual = unsafe {
        controller::controller_from_wrapper((&mut wrapper as *mut Wrapper).cast::<c_void>())
    };
    assert_eq!(actual, expected);
    assert_eq!(wrapper.prefix, [0xa5; 0x10]);
    assert_eq!(wrapper.controller, expected);
}

#[test]
fn preserves_a_null_controller_pointer() {
    let mut wrapper = Wrapper {
        prefix: [0; 0x10],
        controller: std::ptr::null_mut(),
    };
    assert!(unsafe {
        controller::controller_from_wrapper((&mut wrapper as *mut Wrapper).cast::<c_void>())
    }
    .is_null());
}

#[test]
fn selects_only_the_configured_controller_and_valid_mapper_slot() {
    let mut controller: controller::Controller = unsafe { std::mem::zeroed() };
    controller.npad = 3;
    let mut wrapper = Wrapper {
        prefix: [0; 0x10],
        controller: &mut controller,
    };
    let wrapper_ptr = (&mut wrapper as *mut Wrapper).cast::<c_void>();
    unsafe {
        assert_eq!(
            controller::selected_controller(wrapper_ptr, 5, 3),
            Some(wrapper.controller)
        );
        assert!(controller::selected_controller(wrapper_ptr, 5, 0).is_none());
        assert!(controller::selected_controller(wrapper_ptr, -1, 3).is_none());
        assert!(controller::selected_controller(wrapper_ptr, 8, 3).is_none());
        assert!(controller::selected_controller(std::ptr::null_mut(), 0, 0).is_none());
        controller.npad = HANDHELD_NPAD_ID;
        assert_eq!(controller.npad, HANDHELD_NPAD_ID);
        assert_eq!(
            controller::selected_controller(wrapper_ptr, 5, 0),
            Some(wrapper.controller)
        );
        wrapper.controller = std::ptr::null_mut();
        assert!(wrapper.controller.is_null());
        assert!(controller::selected_controller(wrapper_ptr, 0, 0).is_none());
    }
}

#[test]
fn restores_all_overlaid_controller_fields_without_touching_other_fields() {
    let mut controller: controller::Controller = unsafe { std::mem::zeroed() };
    controller.npad = 7;
    controller.autorepeat = [99, 42, 43];
    let physical = ButtonTrace {
        held: 1,
        previous: 2,
        pressed: 4,
        released: 8,
    };
    let saved = controller::ControllerRestore {
        controller: &mut controller,
        physical,
        stick: [0.25, -0.5],
        right_stick: [-0.75, 1.0],
        autorepeat: 16,
        triggers: [0.3, 0.6],
    };
    unsafe {
        saved.restore();
        assert_eq!(controller::trace(&controller), physical);
    }
    assert_eq!(
        [controller.left_stick_x, controller.left_stick_y],
        [0.25, -0.5]
    );
    assert_eq!(
        [controller.right_stick_x, controller.right_stick_y],
        [-0.75, 1.0]
    );
    assert_eq!(
        [controller.left_trigger, controller.right_trigger],
        [0.3, 0.6]
    );
    assert_eq!(controller.autorepeat, [16, 42, 43]);
    assert_eq!(controller.npad, 7);
}
