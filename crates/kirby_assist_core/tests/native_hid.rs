//! Execute the production HID selector with copied native state stubs.
#![allow(dead_code, non_snake_case)]
extern crate self as nnsdk;

mod nn {
    pub mod hid {
        use std::cell::RefCell;
        thread_local! {
            pub static DEVICES: RefCell<Vec<(u32, u32, u32, u64)>> = const { RefCell::new(Vec::new()) };
            pub static READS: RefCell<Vec<(u32, bool)>> = const { RefCell::new(Vec::new()) };
        }
        pub struct NpadStyleSet {
            pub flags: u32,
        }
        #[derive(Default)]
        pub struct NpadHandheldState {
            pub Buttons: u64,
            pub Flags: u32,
        }
        pub type NpadGcState = NpadHandheldState;
        pub unsafe fn GetNpadStyleSet(id: *const u32) -> NpadStyleSet {
            NpadStyleSet {
                flags: DEVICES.with(|d| d.borrow().iter().find(|d| d.0 == *id).map_or(0, |d| d.1)),
            }
        }
        unsafe fn read(state: *mut NpadHandheldState, id: *const u32, gc: bool) {
            READS.with(|r| r.borrow_mut().push((*id, gc)));
            DEVICES.with(|d| {
                if let Some(device) = d.borrow().iter().find(|d| d.0 == *id) {
                    (*state).Flags = device.2;
                    (*state).Buttons = device.3;
                }
            });
        }
        pub unsafe fn GetNpadGcState(s: *mut NpadGcState, id: *const u32) {
            read(s, id, true);
        }
        pub unsafe fn GetNpadFullKeyState(s: *mut NpadHandheldState, id: *const u32) {
            read(s, id, false);
        }
        pub unsafe fn GetNpadHandheldState(s: *mut NpadHandheldState, id: *const u32) {
            read(s, id, false);
        }
        pub unsafe fn GetNpadJoyDualState(s: *mut NpadHandheldState, id: *const u32) {
            read(s, id, false);
        }
        pub unsafe fn GetNpadJoyLeftState(s: *mut NpadHandheldState, id: *const u32) {
            read(s, id, false);
        }
        pub unsafe fn GetNpadJoyRightState(s: *mut NpadHandheldState, id: *const u32) {
            read(s, id, false);
        }
    }
}
#[path = "../../../crates/game_reader/src/game_reader/hid.rs"]
mod native_hid;

#[test]
fn gamecube_uses_its_native_state_reader_not_the_reserved_style_bit() {
    nn::hid::DEVICES.with(|d| *d.borrow_mut() = vec![(0, 0x40, 1, 42)]);
    assert_eq!(unsafe { native_hid::selected_hid_buttons(0) }, Some(42));
    nn::hid::READS.with(|r| assert_eq!(*r.borrow(), vec![(0, true)]));
    nn::hid::DEVICES.with(|d| d.borrow_mut()[0].1 = 0x20);
    assert_eq!(unsafe { native_hid::selected_hid_buttons(0) }, None);
}

#[test]
fn disconnected_primary_does_not_hide_connected_handheld_or_replay_old_buttons() {
    use kirby_assist_core::shared::native_input::HANDHELD_NPAD_ID;
    nn::hid::DEVICES.with(|d| *d.borrow_mut() = vec![(0, 1, 0, 99), (HANDHELD_NPAD_ID, 2, 1, 7)]);
    assert_eq!(unsafe { native_hid::selected_hid_buttons(0) }, Some(7));
    nn::hid::DEVICES.with(|d| d.borrow_mut()[1].2 = 0);
    assert_eq!(unsafe { native_hid::selected_hid_buttons(0) }, None);
}

#[test]
fn another_player_never_falls_back_to_player_one_handheld() {
    use kirby_assist_core::shared::native_input::HANDHELD_NPAD_ID;
    nn::hid::DEVICES.with(|d| *d.borrow_mut() = vec![(1, 4, 0, 99), (HANDHELD_NPAD_ID, 2, 1, 7)]);
    assert_eq!(unsafe { native_hid::selected_hid_buttons(1) }, None);
    nn::hid::DEVICES.with(|d| d.borrow_mut()[0].2 = 1);
    assert_eq!(unsafe { native_hid::selected_hid_buttons(1) }, Some(99));
}

#[test]
fn controller_claim_requires_a_single_connected_non_owner_minus_release() {
    use kirby_assist_core::{live_input::{HID_MINUS, HID_PLUS}, shared::native_input::ControllerSelector};
    let mut selector = ControllerSelector::default();
    let mut pads = [None; 8];
    pads[0] = Some(HID_MINUS);
    pads[1] = Some(HID_MINUS);
    assert_eq!(selector.sample(&pads, 0), (3, None));
    pads[1] = None;
    assert_eq!(selector.sample(&pads, 0), (1, None));
    pads[0] = Some(0);
    pads[1] = Some(HID_MINUS | HID_PLUS);
    selector.sample(&pads, 0);
    pads[1] = Some(HID_MINUS);
    selector.sample(&pads, 0);
    pads[1] = Some(0);
    assert_eq!(selector.sample(&pads, 0), (3, None));
    pads[1] = Some(HID_MINUS);
    selector.sample(&pads, 0);
    pads[1] = Some(0);
    assert_eq!(selector.sample(&pads, 0), (3, Some(1)));
    assert_eq!(selector.sample(&pads, 1), (3, None));
}
