//! Verify the production wrapper reader against the pinned controller offset.
#![allow(dead_code)]
use std::ffi::c_void;

use kirby_assist_core::shared::native_input::ButtonTrace;

use kirby_assist_core::shared::native_input::HANDHELD_NPAD_ID;

#[path = "../../kirby_assist/src/live/controller.rs"]
mod controller;

#[repr(C)]
struct Wrapper {
    prefix: [u8; 0x10],
    controller: *mut controller::Controller,
}

#[test]
fn held_mode_pipeline_preserves_safety_and_reserves_mode_keys_when_overlay_is_unavailable() {
    let modes = include_str!("../../kirby_assist/src/live/mapper/physical_menu.rs");
    let apply = modes.split("fn apply_menu_modes(").nth(1).unwrap();
    for reset in ["state.survival.tech_input = None", "state.survival.tech_output =",
        "state.delivery.policy = None", "state.delivery.mash_stick = None",
        "state.survival.di = None", "state.survival.sdi = None"] {
        assert!(!apply.contains(reset), "held mode erased safety: {reset}");
    }
    let lifecycle = include_str!("../../kirby_assist/src/live/state.rs");
    let suspend = lifecycle.split("fn suspend_automatic_punishes(").nth(1).unwrap()
        .split("fn cancel_rejected_sequence(").next().unwrap();
    for mode in ["survival.oos", "survival.spot_dodge", "combat.reactions"] {
        assert!(!suspend.contains(mode), "held mode erased {mode}");
    }
    let admission = include_str!("../../kirby_assist/src/live/mapper/physical_menu.rs");
    assert!(admission.contains("menu_button_reservation("));
    assert!(admission.contains("let mut state = STATE.try_lock().ok()?;"));
    let mapper = include_str!("../../kirby_assist/src/live/mapper.rs");
    let fallback = mapper.split("return Poll::Assist(ticket, prep, slot);").nth(1).unwrap();
    let restore = fallback.find("prep.restore_physical();").unwrap();
    let abandon = fallback.find("delivery::abandon_mapper_overlay(").unwrap();
    let disabled = fallback.find("if !enabled {").unwrap();
    let consume = fallback.find("consume_menu_input(admission.controller, prep.menu_consumed)").unwrap();
    assert!(restore < abandon && abandon < disabled && disabled < consume);
    assert!(fallback.contains("map_or(Poll::Pass, Poll::Menu)"));
    let gate = mapper.find("if !gate.fresh || !gate.manual_scope").unwrap();
    assert!(gate < mapper.find("sample_tools(state, frame, &gate)").unwrap());
    assert!(!admission.contains("battle_active && passive_execution()"));
}

#[test]
fn mode_consumers_share_resolved_holds_without_removing_dynamic_fences() {
    let lifecycle = include_str!("../../kirby_assist/src/live/state.rs");
    let mapper = include_str!("../../kirby_assist/src/live/mapper/physical_menu.rs");
    let proposals = include_str!("../../kirby_assist/src/live/mapper/proposals.rs");
    let snapshot = include_str!("../../kirby_assist/src/live/evaluate/snapshot.rs");
    let sampling = include_str!("../../kirby_assist/src/live/evaluate/decisions.rs");
    let collection = include_str!("../../kirby_assist/src/reader_client/acquisition/collection.rs");
    assert!(lifecycle.contains("fn held_modes(&self)"));
    assert!(mapper.contains("let modes = state.held_modes();"));
    assert!(snapshot.contains("let modes = state.held_modes();"));
    assert!(snapshot.contains("observe_spacing: state.spacing_allowed()"));
    assert!(snapshot.contains("spacing_allowed: current && state.spacing_allowed()"));
    assert!(collection.contains("if !capture.policy.spacing_allowed"));
    assert!(sampling.contains("let held = snapshot.policy.spacing_allowed"));
    assert!(sampling.contains("state.spacing_allowed()"));
    assert!(lifecycle.contains("action_owner.allows(Owner::Spacing)"));
    assert!(lifecycle.contains("!self.combat.grab_handoff.pending()"));
    assert!(sampling.contains("sample_counter(state, snapshot)"));
    assert!(!sampling.contains("sample_reflect("));
    assert!(proposals.contains("let spacing_active = state.held_modes().spacing_active"));
    assert!(proposals.contains("spacing_held: spacing_active"));
}

#[test]
fn leased_mapper_exits_capture_final_output_without_resampling_physical_packets() {
    let map = reader_function("unsafe fn map_controls(");
    let capture = include_str!("../../../crates/game_reader/src/game_reader/controller_capture.rs");
    let lease = capture.split("impl Drop for RecordingLease").nth(1).unwrap();
    let begin = map.find("recording.then(|| game::controller_capture::begin").unwrap();
    assert!(begin < map.find("if let Some(callback) = SUBSCRIBER.get()").unwrap());
    assert!(begin < map.find("game::sample_mapper").unwrap());
    assert!(map.contains("let _capture = recording.then"));
    let live = include_str!("../../kirby_assist/src/live.rs");
    let active = live.split_once("game::Lease::enter(*base)").unwrap().1.split_once("\n}").unwrap().0;
    let prepare = active.find("mapper::prepare_poll").unwrap();
    assert!(active[..prepare].contains("game::complete() && !passive_execution() && RUNTIME_ENABLED.load"));
    assert!(live.contains("LIVE_EXECUTION.store(config.controls.enabled"));
    assert_eq!(active.matches("original(ctx)").count(), 1);
    assert!(prepare < active.find("original(ctx)").unwrap());
    assert!(active.find("original(ctx)").unwrap() < active.find("poll.finish").unwrap());
    assert!(lease.find("is_aligned()").unwrap() < lease.find("controller::mapped_inputs").unwrap());
    assert!(lease.find("recording_packet_fence()").unwrap() < lease.find("controller::mapped_inputs").unwrap());
    assert!(lease.find("controller::mapped_inputs").unwrap() < lease.find("super::local_packet(").unwrap());
    assert_eq!(lease.matches("controller::mapped_inputs").count(), 1);
    assert!(!lease.contains("controller_from_wrapper"));
    assert!(!lease.contains("trace("));
    let mapper = include_str!("../../kirby_assist/src/live/mapper.rs");
    assert!(mapper.contains("Self::Menu(saved) => saved.restore()"));
    for source in [mapper, include_str!("../../kirby_assist/src/live/mapper/physical_menu.rs"),
        include_str!("../../kirby_assist/src/live/mapper/delivery.rs")] {
        assert!(!source.contains("queries::controller("));
    }
}

fn reader_function(signature: &str) -> &'static str {
    include_str!("../../../crates/game_reader/src/live.rs")
        .split_once(signature).unwrap().1.split_once("\n}").unwrap().0
}

#[test]
fn original_mapper_is_consumed_once_even_if_assist_skips_or_repeats_it() {
    let invoke = reader_function("fn invoke(");
    assert!(invoke.contains("if let Some(call) = m.call.take() {"));
    assert_eq!(invoke.matches("call(m.mappings, m.index, m.output, m.wrapper, m.arg)").count(), 1);
    let map = reader_function("unsafe fn map_controls(");
    let (assisted, standalone) = map.split_once("if let Some(callback) = SUBSCRIBER.get()").unwrap().1
        .rsplit_once("} else {").unwrap();
    assert_eq!(assisted.matches("original!()").count(), 1);
    let saved = assisted.find("call: Some(original!())").unwrap();
    let callback = assisted.find("callback(index, report.cast(), mapped.cast(), &base, invoke, ctx, pad.cast());").unwrap();
    let fallback = assisted.find("invoke(ctx);").unwrap();
    assert!(saved < callback && callback < fallback);
    assert!(!assisted[callback..fallback].contains("return"));
    assert_eq!(standalone.trim().strip_suffix('}').unwrap().trim(),
        "original!()(mappings, index, output, wrapper, arg);");
}

#[test]
fn native_entrypoints_preserve_callback_exclusion() {
    let map = reader_function("unsafe fn map_controls(");
    let guard = map.find("CallbackGuard::acquire(&MAPPING_CALLBACK)").unwrap();
    let command = map.find("if COMMAND_CALLBACK.load(Ordering::Acquire)").unwrap();
    let enabled = map.find("let enabled =").unwrap();
    for blocked in [&map[guard..command], &map[command..enabled]] {
        assert!(blocked.find("original!()(mappings, index, output, wrapper, arg)").unwrap()
            < blocked.find("return;").unwrap());
        assert!(!blocked.contains("sample_mapper("));
    }
    let commands = reader_function("unsafe fn observe_commands(");
    let original = commands.find("let flags = original!()(object, category)").unwrap();
    assert_eq!(commands.matches("original!()").count(), 1);
    assert!(commands.find("CallbackGuard::acquire(&COMMAND_CALLBACK)").unwrap() < original);
    let id = commands.find("game::battle_object_id(object)").unwrap();
    let checks = &commands[original..id];
    assert!(checks.contains("callback_guard.is_none()"));
    assert!(checks.contains("MAPPING_CALLBACK.load(Ordering::Acquire)"));
    assert!(checks.contains("!game::object_pointer_aligned(object)"));
    assert!(checks.contains("return flags;"));
    assert!(commands.find("game::module_accessor(id) != object").unwrap()
        < commands.find("game::scene_status(object)").unwrap());
    assert!(commands.trim_end().ends_with("flags"));
    let exchange = reader_function("fn exchange(");
    let guard = exchange.find("api::FACT if subscriber_active() && MAPPING_CALLBACK.load").unwrap();
    assert!(guard < exchange.find("facts::read(").unwrap());
}

#[test]
fn master_toast_waits_for_a_usable_native_display_before_starting_expiry() {
    let menu = include_str!("../../kirby_assist/src/live/settings_menu/menu.rs");
    let draw = menu.split("unsafe extern \"C\" fn draw()").nth(1).unwrap()
        .split("#[path = \"presentation.rs\"]").next().unwrap();
    assert!(draw.find("display_size()").unwrap()
        < draw.find("current_master_status(now)").unwrap());
    assert!(draw.contains("toast_display.and_then(|_| current_master_status(now))"));
}

#[test]
fn scene_worker_reserves_assist_mapper_and_rechecks_freshness_before_mutation() {
    let menu = include_str!("../../kirby_assist/src/live/settings_menu/menu.rs");
    let poll = menu.split("unsafe fn poll_scene_menu()").nth(1).unwrap()
        .split("/// Pending master-switch notification").next().unwrap();
    let mapping = poll.find("CallbackGuard::acquire(").unwrap();
    let scene = poll.find("super::scene_sample(now)").unwrap();
    let maintenance = poll.find("super::poll_maintenance()").unwrap();
    let state = poll.find("STATE.try_lock()").unwrap();
    assert!(mapping < scene && scene < maintenance && maintenance < state);
    let reserved = &poll[mapping..scene];
    assert!(reserved.contains("&super::super::MAPPING_CALLBACK"));
    assert!(reserved.contains("LAST_MAPPER_INPUT.try_lock()"));
    assert!(reserved.contains("now.saturating_duration_since(seen)"));
    assert!(reserved.contains("TRAINING_MODAL_HANDOFF.load"));
    assert!(reserved.contains("TRAINING_PASSTHROUGH.load"));
    assert!(!poll[mapping..].contains("drop(_mapping)"));
    let live = include_str!("../../kirby_assist/src/live.rs");
    let contended = live.split_once("CallbackGuard::acquire(&MAPPING_CALLBACK) else {").unwrap().1
        .split_once("};").unwrap().0;
    assert!(contended.find("original(ctx);").unwrap() < contended.find("return;").unwrap());
    assert!(!contended.contains("prepare_poll("));
}

#[test]
fn startup_locks_assistance_before_workers_and_resolves_reader_before_registration() {
    let live = include_str!("../../kirby_assist/src/live.rs");
    let install = live.split_once("pub fn install()").unwrap().1;
    let lock = install.find("MASTER_IN_MATCH.store(true, Ordering::Release)").unwrap();
    assert!(lock < install.find("settings_menu::install()").unwrap());
    assert!(lock < install.find("master_switch::install()").unwrap());
    let reader = reader_function("pub fn install()");
    assert!(reader.find("resolve_battle_startup()").unwrap() < reader.find("add_hook(common)").unwrap());
}

#[test]
fn hid_worker_does_not_read_native_scene_or_fighter_memory() {
    let source = include_str!("../../kirby_assist/src/live/runtime.rs");
    let worker = source.split("pub(super) mod master_switch {").nth(1).unwrap();
    assert!(!worker.contains("observations::"));
    assert!(!worker.contains("game::module_accessor"));
    assert!(!worker.contains("game::status_kind"));
    let mapper = include_str!("../../kirby_assist/src/live/mapper.rs");
    assert!(mapper.find("admit_mapper_callback").unwrap()
        < mapper.find("feature_activity_allowed()").unwrap());
    assert!(!mapper.split("admit_mapper_callback").next().unwrap()
        .contains("!RUNTIME_ENABLED.load"));
}

#[test]
fn every_pre_admission_menu_fallback_uses_the_controller_only_training_gate() {
    let mapper = include_str!("../../kirby_assist/src/live/mapper.rs");
    let poll = mapper.split("unsafe fn prepare_poll(").nth(1).unwrap()
        .split("unsafe fn prepare_mapper_overlay(").next().unwrap();
    assert!(poll.contains("let menu = || prepare_standalone_menu(wrapper, index)"));
    for fallback in ["if !sampled {", "let Some(slot) = flush_delivery() else {",
        "let Some(admission) = admit_mapper_callback(wrapper, index) else {"] {
        let branch = poll.split(fallback).nth(1).unwrap().split("return menu();").next().unwrap();
        assert!(!branch.contains("prepare_mapper_overlay("));
        assert!(poll.split(fallback).nth(1).unwrap().contains("return menu();"));
    }
    let admission = include_str!("../../kirby_assist/src/live/mapper/physical_menu.rs");
    let fallback = admission.split("unsafe fn prepare_standalone_menu(").nth(1).unwrap()
        .split("pub(in crate::live::mapper) unsafe fn enter_training_passthrough(").next().unwrap();
    let training = fallback.find("enter_training_passthrough(controller, config, index)").unwrap();
    assert!(fallback.find("selected_controller(wrapper, index, master_switch::player())").unwrap() < training);
    assert!(fallback.find("controller::connected(controller)").unwrap() < training);
    assert!(training < fallback.find("training::finish_passthrough(training)").unwrap());
    assert!(training < fallback.find("STATE.try_lock()").unwrap());
    assert!(training < fallback.find("consume_menu_input(controller, consumed)").unwrap());
    for combat in ["live_match_ticket(", "game::with_current(", "publish_reader_route(", "admit_selected_route("] {
        assert!(!fallback.contains(combat), "fallback must not require {combat}");
    }
}

#[test]
fn native_scene_publication_and_contended_sampling_fail_closed() {
    let admission = include_str!("../../kirby_assist/src/live/mapper.rs");
    let admission = admission.split("unsafe fn admit_mapper_callback(").nth(1).unwrap();
    let publish = admission.find("settings_menu::observe_scene(ready, training_mode)").unwrap();
    let training = admission[..publish].split_whitespace().collect::<String>();
    assert!(training.contains("game::with_current(|sample,_|sample.training!=0)"));
    assert!(publish < admission.find("!RUNTIME_ENABLED.load").unwrap());
    let standalone_source = include_str!("../../kirby_assist/src/live/mapper/physical_menu.rs");
    let standalone = standalone_source.split("unsafe fn prepare_standalone_menu(").nth(1).unwrap()
        .split("pub(in crate::live::mapper) unsafe fn enter_training_passthrough(").next().unwrap();
    let refresh = standalone.find("refresh_master_match_lock(menu_ready_go)").unwrap();
    assert!(refresh < standalone.find("!RUNTIME_ENABLED.load").unwrap());
    assert!(standalone.find("!RUNTIME_ENABLED.load").unwrap()
        < standalone.find("STATE.try_lock()").unwrap());
    let live = include_str!("../../kirby_assist/src/live.rs");
    let presence = live.split_once("game::Lease::enter(*base)").unwrap().1
        .split_once("mapper::prepare_poll(").unwrap().0;
    assert!(presence.contains("settings_menu::observe_scene(ready, game::is_training_mode())"));
    assert!(presence.contains("ready == Some(true) || base.intro != 0"));
    let mapper = include_str!("../../kirby_assist/src/live/mapper.rs");
    let prepare = mapper.split("unsafe fn prepare_mapper_overlay(").nth(1).unwrap()
        .split("unsafe fn compose_overlay(").next().unwrap();
    assert!(prepare.find("!output.cast::<MappedInputs>().is_aligned()").unwrap()
        < prepare.find("trace(controller)").unwrap());
    let sampling = prepare.find("let Some((menu_consumed, assist)) = update_mapper_menu_and_input(").unwrap();
    let bypass = prepare.split_once("if !assist {").unwrap().1.split_once("refresh_selected_fighter(index)").unwrap().0;
    assert!(bypass.contains("return Some(prep);"));
    let passthrough = prepare[sampling..].find("return Some(prep);").unwrap() + sampling;
    assert!(sampling < passthrough && passthrough < prepare.find("refresh_selected_fighter(index)").unwrap());
    assert!(prepare.find("prep.menu_consumed = menu_consumed").unwrap()
        < prepare.find("refresh_selected_fighter(index)").unwrap());
    let map = mapper.split("unsafe fn prepare_poll(").nth(1).unwrap();
    let handoff = map.find("training::finish_passthrough(training_mode)").unwrap();
    let blocked = map[handoff..].find("if TRAINING_PASSTHROUGH.load(Ordering::Acquire)").unwrap() + handoff;
    assert!(blocked < map.find("prepare_mapper_overlay(").unwrap());
}

#[test]
fn raw_overlay_only_changes_controller_reports_and_restores_them() {
    use kirby_assist_core::shared::native_input::*;
    let mut native: controller::Controller = unsafe { std::mem::zeroed() };
    native.autorepeat = [3, 4, 5];
    native.npad = 2;
    native.current_buttons = MAPPER_A | MAPPER_L;
    native.just_down = native.current_buttons;
    native.left_trigger = 0.6;
    unsafe {
        let saved = controller::consume_menu_input(&mut native, MAPPER_L).unwrap();
        assert_eq!(native.current_buttons, MAPPER_A);
        assert_eq!(native.just_down, MAPPER_A);
        assert_eq!(native.left_trigger, 0.);
        assert_eq!(native.autorepeat, [3, 4, 5]);
        saved.apply(ButtonTrace {
            held: MAPPER_A | MAPPER_DPAD_UP | MAPPER_DPAD_DOWN | (1 << 31),
            previous: MAPPER_A | MAPPER_DPAD_LEFT | MAPPER_DPAD_RIGHT,
            pressed: u32::MAX,
            released: u32::MAX,
        }, [-2., 0.4], [0., 2.], 0);
        assert_eq!(native.current_buttons, MAPPER_A);
        assert_eq!(native.previous_buttons, MAPPER_A);
        assert_eq!(native.just_down | native.just_release, 0);
        assert_eq!(native.left_trigger, 0.6);
        assert_eq!([native.left_stick_x, native.left_stick_y], [-1., 0.4]);
        assert_eq!([native.right_stick_x, native.right_stick_y], [0., 1.]);
        saved.restore();
    }
    assert_eq!(native.current_buttons, MAPPER_A | MAPPER_L);
    assert_eq!(native.just_down, native.current_buttons);
    assert_eq!(native.left_trigger, 0.6);
    assert_eq!(native.autorepeat, [3, 4, 5]);
    assert_eq!(native.npad, 2);
}

#[test]
fn menu_only_fallback_reserves_both_held_assists_even_with_an_invalid_axis() {
    use kirby_assist_core::shared::native_input::*;
    let bound = MAPPER_L | MAPPER_X;
    let reserved = menu_button_reservation(true, 0, bound);
    let bound = bound | MAPPER_DIGITAL_L;
    let mut native: controller::Controller = unsafe { std::mem::zeroed() };
    native.left_stick_x = f32::NAN;
    native.left_trigger = 0.75;
    native.right_trigger = 0.5;
    for physical in [
        ButtonTrace { held: bound | MAPPER_A, pressed: bound | MAPPER_A, ..Default::default() },
        ButtonTrace { held: bound | MAPPER_A, previous: bound | MAPPER_A, ..Default::default() },
        ButtonTrace { held: MAPPER_A, previous: bound | MAPPER_A, released: bound, ..Default::default() },
    ] {
        native.current_buttons = physical.held;
        native.previous_buttons = physical.previous;
        native.just_down = physical.pressed;
        native.just_release = physical.released;
        let saved = unsafe { controller::consume_menu_input(&mut native, reserved) }.unwrap();
        let mapped = unsafe { controller::trace(&native) };
        assert_eq!(mapped.held, MAPPER_A);
        assert_eq!(mapped.previous, physical.previous & MAPPER_A);
        assert_eq!(mapped.pressed, physical.pressed & MAPPER_A);
        assert_eq!(mapped.released, 0);
        assert!(native.left_stick_x.is_nan());
        assert_eq!([native.left_trigger, native.right_trigger], [0., 0.5]);
        unsafe { saved.restore() };
        assert_eq!(unsafe { controller::trace(&native) }, physical);
        assert_eq!([native.left_trigger, native.right_trigger], [0.75, 0.5]);
    }
}

#[test]
fn reserving_l_preserves_manual_zl_jump() {
    use kirby_assist_core::shared::native_input::*;
    use kirby_assist_core::manual_controls::{ManualOverlay, TurboOutput};
    let mut native: controller::Controller = unsafe { std::mem::zeroed() };
    let jump = MAPPER_ZL | MAPPER_DIGITAL_L;
    native.current_buttons = MAPPER_L | jump;
    native.just_down = MAPPER_L | jump;
    native.left_trigger = 0.75;
    let reserved = menu_button_reservation(true, 0, MAPPER_L);
    let saved = unsafe { controller::consume_menu_input(&mut native, reserved) }.unwrap();
    assert_eq!(unsafe { controller::trace(&native) }.held, jump);
    assert_eq!(native.left_trigger, 0.75);

    let manual = ManualOverlay::default().apply_controls(
        saved.physical, [0.; 2], TurboOutput::default(), reserved, 0, 0,
    );
    assert!(unsafe { saved.apply(manual.buttons, manual.stick, [0.; 2], manual.owned_buttons) });
    assert_eq!(unsafe { controller::trace(&native) }.held, jump);
    assert_eq!(native.left_trigger, 0.75);
    unsafe { saved.restore() };
    assert_eq!(unsafe { controller::trace(&native) }.held, MAPPER_L | jump);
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
    assert_eq!(controller.autorepeat, [99, 42, 43]);
    assert_eq!(controller.npad, 7);
}

#[test]
fn report_writes_stay_in_bounds_and_invalid_sticks_preserve_all_bytes() {
    use controller::Controller;
    use kirby_assist_core::shared::native_input::*;
    use std::mem::{offset_of, size_of};
    #[repr(align(16))]
    struct Buffer([u8; size_of::<Controller>() + 32]);
    let mut bytes = Buffer([0x35; size_of::<Controller>() + 32]);
    let controller = unsafe { bytes.0.as_mut_ptr().add(16).cast::<Controller>() };
    let original = bytes.0;
    let allowed = [
        offset_of!(Controller, current_buttons), offset_of!(Controller, previous_buttons),
        offset_of!(Controller, just_down), offset_of!(Controller, just_release),
        offset_of!(Controller, left_stick_x), offset_of!(Controller, left_stick_y),
        offset_of!(Controller, right_stick_x), offset_of!(Controller, right_stick_y),
        offset_of!(Controller, left_trigger), offset_of!(Controller, right_trigger),
    ];
    unsafe {
        let saved = controller::consume_menu_input(controller, MAPPER_L | MAPPER_R).unwrap();
        let report = ButtonTrace { held: MAPPER_A, previous: MAPPER_B, pressed: 0, released: 0 };
        assert!(saved.apply(report, [-1., 0.5], [0.25, 1.], MAPPER_L | MAPPER_R));
        for (i, byte) in bytes.0.iter().enumerate() {
            if !allowed.iter().any(|&offset| (16 + offset..20 + offset).contains(&i)) {
                assert_eq!(*byte, original[i], "unexpected write at {i}");
            }
        }
        saved.restore();
        assert_eq!(bytes.0, original);
        let saved = controller::ControllerRestore {
            controller, physical: controller::trace(controller),
            stick: controller::left_stick(controller), right_stick: controller::right_stick(controller),
            triggers: controller::triggers(controller),
        };
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert!(!saved.apply(report, [bad, 0.], [0.; 2], MAPPER_L));
            assert!(!saved.apply(report, [0.; 2], [0., bad], MAPPER_R));
            assert_eq!(bytes.0, original);
        }
    }
}

#[test]
fn idle_render_returns_before_clock_locks_or_imgui() {
    let menu = include_str!("../../kirby_assist/src/live/settings_menu/menu.rs");
    let draw = menu.split("unsafe extern \"C\" fn draw()").nth(1).unwrap()
        .split("#[path = \"presentation.rs\"]").next().unwrap();
    let idle = draw.find("if !toast_requested && hud.is_none() && !menu_visible").unwrap();
    let early = draw[idle..].find("return;").unwrap() + idle;
    for marker in ["Instant::now()", ".try_lock()", "display_size()"] {
        assert!(early < draw.find(marker).unwrap());
    }
    assert!(!menu.contains("thread_local!"));
    assert!(!draw.contains("println!"));
}
