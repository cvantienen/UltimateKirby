#![allow(dead_code)]

#[path = "../src/game_reader/scene.rs"]
mod scene;
#[path = "../src/game_reader/sampling.rs"]
mod sampling;
#[allow(unused_imports)]
#[path = "../src/game_reader/recording.rs"]
mod recording;
#[path = "../src/game_reader/frame_clock.rs"]
mod frame_clock;
#[path = "support/recorder_loss.rs"]
mod loss_tests;

#[path = "../src/game_reader/controller.rs"]
mod controller;
#[path = "../src/game_reader/controller_capture.rs"]
mod controller_capture;
#[path = "../src/game_reader/metadata.rs"]
mod metadata;
use game_reader_api::input::HANDHELD_NPAD_ID;
use std::ffi::c_void;
use recording::LocalPacket;
thread_local! {
    static CAPTURE_GENERATION: std::cell::Cell<Option<(u64, u64)>> = const { std::cell::Cell::new(None) };
    static PACKET: std::cell::Cell<Option<LocalPacket>> = const { std::cell::Cell::new(None) };
    static LOST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
fn recording_packet_fence() -> Option<(u64, u64)> { CAPTURE_GENERATION.get() }
fn local_packet(packet: LocalPacket) { PACKET.set(Some(packet)); }
fn local_packet_dropped() { LOST.set(true); }

#[test]
fn standalone_recorder_copies_both_sides_of_mapping_and_rejects_changed_generation() {
    // The pinned controller prefix contains only integers, floats and byte arrays.
    let mut pad: controller::Controller = unsafe { std::mem::zeroed() };
    pad.connected = 1;
    pad.current_buttons = 3;
    pad.left_stick_y = -0.75;
    let mut wrapper: [*mut controller::Controller; 3] = [std::ptr::null_mut(), std::ptr::null_mut(), &mut pad];
    let wrapper = wrapper.as_mut_ptr().cast();
    let mut mapped = controller::MappedInputs { buttons: 0, left_x: 0, left_y: 0, right_x: 0, right_y: 0 };
    let output = std::ptr::addr_of_mut!(mapped).cast();
    CAPTURE_GENERATION.set(Some((7, 0)));
    let capture = unsafe { controller_capture::begin(wrapper, 0, output) };
    mapped.buttons = 8;
    drop(capture);
    let packet = PACKET.take().unwrap();
    assert_eq!(packet.fence, (7, 0));
    let observation = packet.observation;
    assert!(observation.detached);
    assert_eq!(observation.physical.unwrap().sticks[1], -0.75);
    assert_eq!(observation.physical.unwrap().buttons, 3);
    assert_eq!(observation.mapped.unwrap().buttons, u64::from(mapped.buttons));
    assert_eq!(pad.current_buttons, 3);
    let capture = unsafe { controller_capture::begin(wrapper, 0, output) };
    CAPTURE_GENERATION.set(Some((8, 0)));
    drop(capture);
    assert!(PACKET.take().is_none() && LOST.get());
}

#[repr(C)]
struct Wrapper {
    prefix: [u8; 0x10],
    controller: *mut controller::Controller,
}

#[test]
fn passthrough_polls_keep_separate_physical_and_mapped_states_without_an_assist_lease() {
    let mut pad: controller::Controller = unsafe { std::mem::zeroed() };
    pad.connected = 1;
    let mut wrapper = Wrapper { prefix: [0; 0x10], controller: &mut pad };
    let ptr = std::ptr::addr_of_mut!(wrapper).cast();
    let mut mapped = controller::MappedInputs::default();
    CAPTURE_GENERATION.set(Some((9, 1)));
    for (physical, result) in [(42, 7), (0, 8)] {
        pad.current_buttons = physical;
        let lease = unsafe { controller_capture::begin(ptr, 2, std::ptr::addr_of_mut!(mapped).cast()) };
        // Temporary overlays must not replace the physical report already captured.
        pad.current_buttons = 99;
        mapped.buttons = result;
        drop(lease);
        let poll = PACKET.take().unwrap().observation;
        assert!(poll.detached && !poll.current);
        assert_eq!((poll.index, poll.object), (2, 0));
        assert_eq!(poll.physical.unwrap().buttons, u64::from(physical));
        assert_eq!(poll.mapped.unwrap().buttons, u64::from(mapped.buttons));
        assert!(poll.mapped_captured.unwrap() >= poll.captured);
        assert_eq!(pad.current_buttons, 99);
    }
}

#[test]
fn invalid_or_disconnected_pads_cannot_publish_controller_packets() {
    let mut pad: controller::Controller = unsafe { std::mem::zeroed() };
    CAPTURE_GENERATION.set(Some((7, 1)));
    for (index, connected, stick, dropped) in [
        (-1, 1, 0., false), (8, 1, 0., false), (0, 0, 0., false),
        (0, 1, f32::NAN, true), (0, 1, f32::INFINITY, true),
    ] {
        pad.connected = connected;
        pad.right_stick_x = stick;
        let mut wrapper = Wrapper { prefix: [0; 0x10], controller: &mut pad };
        let ptr = std::ptr::addr_of_mut!(wrapper).cast();
        drop(unsafe { controller_capture::begin(ptr, index, std::ptr::null()) });
        assert!(PACKET.take().is_none());
        assert_eq!(LOST.take(), dropped);
    }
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
        assert_eq!(controller::local_controller(pointer, 2), Some((wrapper.controller, 6)));
        assert!(controller::selected_controller(pointer, 2, 0).is_none());
        (*wrapper.controller).npad = HANDHELD_NPAD_ID;
        assert_eq!(controller::local_controller(pointer, 7), Some((wrapper.controller, 0)));
        assert_eq!(controller::selected_controller(pointer, 7, 0), Some(wrapper.controller));
        assert!(controller::selected_controller(pointer, 7, 1).is_none());
        (*wrapper.controller).npad = 8;
        assert!(controller::local_controller(pointer, 2).is_none());
        assert!(controller::local_controller(pointer, -1).is_none());
        assert!(controller::local_controller(pointer, 8).is_none());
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
