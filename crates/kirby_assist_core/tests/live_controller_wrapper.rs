//! Verify the production wrapper reader against the pinned controller offset.
#![allow(dead_code)]
use std::ffi::c_void;

use kirby_assist_core::shared::native_input::ButtonTrace;

use kirby_assist_core::shared::native_input::HANDHELD_NPAD_ID;

#[path = "../../../src/game_reader/controller.rs"]
mod controller;

#[repr(C)]
struct Wrapper {
    prefix: [u8; 0x10],
    controller: *mut controller::Controller,
}

#[test]
fn held_mode_pipeline_preserves_safety_and_reserves_failed_overlay_inputs() {
    let modes = include_str!("../../../src/live/mapper/physical_menu.rs");
    let apply = modes.split("pub(super) fn apply_menu_modes(").nth(1).unwrap();
    for reset in ["state.survival.tech_input = None", "state.survival.tech_output =",
        "state.delivery.policy = None", "state.delivery.mash_stick = None",
        "state.survival.di = None", "state.survival.sdi = None"] {
        assert!(!apply.contains(reset), "held mode erased safety: {reset}");
    }
    let lifecycle = include_str!("../../../src/live/session/state.rs");
    assert!(lifecycle.contains("if !modes.retain_suspended_out_of_shield()"));
    let admission = include_str!("../../../src/live/mapper/admission.rs");
    assert!(admission.contains("fallback_menu_buttons("));
    assert!(admission.contains("let Ok(mut state) = STATE.try_lock() else"));
    let live = include_str!("../../../src/live.rs");
    let fallback = live.split("if preparation.restore.is_none() {").nth(1).unwrap();
    assert!(fallback.find("mapper::prepare_standalone_menu").unwrap() < fallback.find("original!()").unwrap());
}

#[test]
fn leased_mapper_exits_capture_final_output_without_resampling_physical_packets() {
    let live = include_str!("../../../src/live.rs");
    let map = live.split("unsafe fn map_controls(").nth(1).unwrap()
        .split("// Exported ControlModule symbol").next().unwrap();
    let lease = map.split("impl Drop for RecordingLease").nth(1).unwrap()
        .split("let _recording_lease").next().unwrap();
    assert!(map.find("game::sample_mapper").unwrap() < map.find("controller::selected_controller").unwrap());
    assert!(map.find("coordinator_capture_current").unwrap() < map.find("controller::selected_controller").unwrap());
    assert!(lease.find("game::local_packet").unwrap() < lease.find("if let Some(sample)").unwrap());
    assert!(lease.find("is_aligned()").unwrap() < lease.find("controller::mapped_inputs").unwrap());
    assert!(lease.find("queries::recording_enabled()").unwrap() < lease.find("controller::mapped_inputs").unwrap());
    assert!(lease.find("queries::final_mapped").unwrap() < lease.find("queries::finish").unwrap());
    assert!(!lease.contains("controller_from_wrapper"));
    assert!(!lease.contains("trace("));
    assert_eq!(map.matches("mapper::restore_passthrough(saved, index)").count(), 7);
    let mapper = include_str!("../../../src/live/mapper.rs");
    let restore = mapper.split("pub(super) unsafe fn restore_passthrough(").nth(1).unwrap()
        .split("unsafe fn compose_overlay").next().unwrap();
    assert!(restore.find("queries::controller").unwrap() < restore.find("saved.restore()").unwrap());
    assert!(!restore.contains("trace("));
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
    assert_eq!(commands.matches("game::object_pointer_aligned(object)").count(), 3);
    assert!(!commands.contains("object.is_aligned()"));
    assert!(commands.find("MAPPING_CALLBACK.load(Ordering::Acquire)").unwrap()
        < commands.find("observe_master_presence(").unwrap());
    assert!(commands.find("game::module_accessor(id) == object").unwrap()
        < commands.find("observe_master_presence(").unwrap());
    let observe = include_str!("../../../src/game_reader/live/observation.rs");
    let entry = observe.split("pub(super) unsafe fn observe_fighter(").nth(1).unwrap();
    assert!(entry.find("FighterObservationGuard::acquire()").unwrap()
        < entry.find("admit_fighter_observation(").unwrap());
}

#[test]
fn master_toast_waits_for_a_usable_native_display_before_starting_expiry() {
    let menu = include_str!("../../../src/live/settings_menu/menu.rs");
    let draw = menu.split("unsafe extern \"C\" fn draw()").nth(1).unwrap()
        .split("include!(\"presentation.rs\")").next().unwrap();
    assert!(draw.find("display_size()").unwrap()
        < draw.find("current_master_status(now)").unwrap());
    assert!(draw.contains("toast_display.and_then(|_| current_master_status(now))"));
}

#[test]
fn hid_worker_does_not_read_native_scene_or_fighter_memory() {
    let worker = include_str!("../../../src/live/session/master_switch.rs");
    assert!(!worker.contains("observations::"));
    assert!(!worker.contains("game::module_accessor"));
    assert!(!worker.contains("game::status_kind"));
    let live = include_str!("../../../src/live.rs");
    let mapper = live.split("unsafe fn map_controls(").nth(1).unwrap()
        .split("unsafe fn observe_commands(").next().unwrap();
    assert!(mapper.find("mapper::admit_mapper_callback").unwrap()
        < mapper.find("feature_activity_allowed()").unwrap());
    assert!(!mapper.split("mapper::admit_mapper_callback").next().unwrap()
        .contains("!RUNTIME_ENABLED.load"));
}

#[test]
fn native_scene_publication_and_contended_sampling_fail_closed() {
    let admission = include_str!("../../../src/live/mapper/admission.rs");
    let publish = admission.find("settings_menu::observe_scene(ready, game::is_training_mode())").unwrap();
    assert!(publish < admission.find("!RUNTIME_ENABLED.load").unwrap());
    let standalone = admission.split("pub(super) unsafe fn prepare_standalone_menu(").nth(1).unwrap()
        .split("pub(super) unsafe fn enter_training_passthrough(").next().unwrap();
    assert!(standalone.find("refresh_master_match_lock(menu_ready_go)").unwrap()
        < standalone.find("!RUNTIME_ENABLED.load").unwrap());
    assert!(standalone.find("!RUNTIME_ENABLED.load").unwrap()
        < standalone.find("STATE.try_lock()").unwrap());
    let live = include_str!("../../../src/live.rs");
    let presence = live.split("unsafe fn observe_master_presence(").nth(1).unwrap()
        .split("unsafe fn install_mapper_if_ready(").next().unwrap();
    assert!(presence.contains("settings_menu::observe_scene(ready, game::is_training_mode())"));
    let mapper = include_str!("../../../src/live/mapper.rs");
    let prepare = mapper.split("pub(super) unsafe fn prepare_mapper_overlay(").nth(1).unwrap()
        .split("unsafe fn compose_overlay(").next().unwrap();
    assert!(prepare.find("!output.cast::<MappedInputs>().is_aligned()").unwrap()
        < prepare.find("trace(controller)").unwrap());
    let sampling = prepare.find("if !update_mapper_menu_and_input(").unwrap();
    let passthrough = prepare[sampling..].find("return Some(prep);").unwrap() + sampling;
    assert!(sampling < passthrough && passthrough < prepare.find("refresh_selected_fighter(index)").unwrap());
    let map = live.split("unsafe fn map_controls(").nth(1).unwrap()
        .split("unsafe fn observe_commands(").next().unwrap();
    let handoff = map.find("training::finish_passthrough(training_test_mode)").unwrap();
    let blocked = map[handoff..].find("if TRAINING_PASSTHROUGH.load(Ordering::Acquire)").unwrap() + handoff;
    assert!(blocked < map.find("mapper::prepare_mapper_overlay(").unwrap());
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
fn local_mapper_capture_accepts_other_valid_npads_without_selecting_a_fighter() {
    let mut native: controller::Controller = unsafe { std::mem::zeroed() };
    native.npad = 6;
    let mut wrapper = Wrapper { prefix: [0; 0x10], controller: &mut native };
    let pointer = (&mut wrapper as *mut Wrapper).cast();
    unsafe {
        assert_eq!(controller::local_controller(pointer, 2), Some(wrapper.controller));
        assert!(controller::selected_controller(pointer, 2, 0).is_none());
        (*wrapper.controller).npad = HANDHELD_NPAD_ID;
        assert_eq!(controller::local_controller(pointer, 7), Some(wrapper.controller));
        (*wrapper.controller).npad = 8;
        assert!(controller::local_controller(pointer, 2).is_none());
        assert!(controller::local_controller(pointer, -1).is_none());
        assert!(controller::local_controller(pointer, 8).is_none());
    }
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
fn rejects_misaligned_wrapper_and_controller_before_reading_fields() {
    let mut storage = [0usize; 4];
    let misaligned_wrapper = unsafe { storage.as_mut_ptr().cast::<u8>().add(1).cast::<c_void>() };
    assert!(unsafe { controller::selected_controller(misaligned_wrapper, 0, 0) }.is_none());
    let mut wrapper = Wrapper {
        prefix: [0; 0x10],
        controller: unsafe { storage.as_mut_ptr().cast::<u8>().add(1).cast() },
    };
    assert!(unsafe {
        controller::selected_controller((&mut wrapper as *mut Wrapper).cast(), 0, 0)
    }.is_none());
}

#[test]
fn mapped_packet_copy_does_not_alias_later_native_output() {
    let mut native = controller::MappedInputs {
        buttons: 17, left_x: -23, left_y: 42, right_x: 6, right_y: -7,
    };
    let copied = unsafe { controller::mapped_inputs((&native as *const controller::MappedInputs).cast()) };
    native.buttons = 99;
    native.left_x = 127;
    assert_eq!((copied.buttons, copied.left_x, copied.left_y, copied.right_x, copied.right_y),
        (17, -23, 42, 6, -7));
    assert_eq!((native.buttons, native.left_x), (99, 127));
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
