#![allow(dead_code)]

#[path = "../../../crates/game_reader/src/game_reader/sampling.rs"]
mod sampling;
#[allow(unused_imports)]
#[path = "../../../crates/game_reader/src/game_reader/recording.rs"]
mod recording;
#[path = "../../../crates/game_reader/src/game_reader/frame_clock.rs"]
mod frame_clock;
#[path = "../../../crates/game_reader/src/game_reader/transport.rs"]
mod transport;
#[path = "../../../crates/game_reader/src/game_reader/recorder.rs"]
mod recorder;
#[path = "../../game_reader/tests/support/recorder_loss.rs"]
mod loss_tests;

#[path = "../../../crates/game_reader/src/game_reader/controller.rs"]
mod controller;
#[path = "../../../crates/game_reader/src/game_reader/controller_capture.rs"]
mod controller_capture;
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
fn unchanged_reports_do_not_trigger_native_restoration_even_with_nan_axes() {
    use kirby_assist_core::bridge::api::Report;
    let physical = Report { left_trigger: f32::NAN, ..Report::default() };
    let mut proposed = physical;
    assert!(!controller::overlay_changed(&physical, &proposed));
    proposed.just_release = 1;
    assert!(controller::overlay_changed(&physical, &proposed));
    proposed = physical;
    proposed.right_stick_y = 0.5;
    assert!(controller::overlay_changed(&physical, &proposed));
}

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
