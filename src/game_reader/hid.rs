//! Native HID sampling; the master worker retains ownership of its 16 ms loop.
use kirby_assist_core::shared::native_input::HANDHELD_NPAD_ID;

const NPAD_STYLE_FULL_KEY: u32 = 0x1;
const NPAD_STYLE_HANDHELD: u32 = 0x2;
const NPAD_STYLE_JOY_DUAL: u32 = 0x4;
const NPAD_STYLE_JOY_LEFT: u32 = 0x8;
const NPAD_STYLE_JOY_RIGHT: u32 = 0x10;
const NPAD_STYLE_GAMECUBE: u32 = 0x40;
const NPAD_CONNECTED: u32 = 0x1;

pub(crate) unsafe fn selected_hid_buttons(player: u32) -> Option<u64> {
    use std::sync::atomic::{AtomicBool, Ordering};
    static FIRST_SAMPLE: AtomicBool = AtomicBool::new(false);
    let first = !FIRST_SAMPLE.swap(true, Ordering::Relaxed);
    if first {
        println!("[kirby_assist] HID: first sample begin");
    }
    let buttons = read_selected_hid_buttons(player);
    if first {
        println!(
            "[kirby_assist] HID: first sample completed; connected={}",
            buttons.is_some()
        );
    }
    buttons
}

unsafe fn read_selected_hid_buttons(player: u32) -> Option<u64> {
    let ids = [
        player,
        if player == 0 {
            HANDHELD_NPAD_ID
        } else {
            u32::MAX
        },
    ];
    for id in ids {
        if id == u32::MAX {
            continue;
        }
        let style = nnsdk::nn::hid::GetNpadStyleSet(&id).flags;
        if style & NPAD_STYLE_GAMECUBE != 0 {
            let mut state = nnsdk::nn::hid::NpadGcState::default();
            nnsdk::nn::hid::GetNpadGcState(&mut state, &id);
            if state.Flags & NPAD_CONNECTED != 0 {
                return Some(state.Buttons);
            }
            continue;
        }
        let mut state = nnsdk::nn::hid::NpadHandheldState::default();
        if style & NPAD_STYLE_FULL_KEY != 0 {
            nnsdk::nn::hid::GetNpadFullKeyState(&mut state, &id);
        } else if style & NPAD_STYLE_HANDHELD != 0 {
            nnsdk::nn::hid::GetNpadHandheldState(&mut state, &id);
        } else if style & NPAD_STYLE_JOY_DUAL != 0 {
            nnsdk::nn::hid::GetNpadJoyDualState(&mut state, &id);
        } else if style & NPAD_STYLE_JOY_LEFT != 0 {
            nnsdk::nn::hid::GetNpadJoyLeftState(&mut state, &id);
        } else if style & NPAD_STYLE_JOY_RIGHT != 0 {
            nnsdk::nn::hid::GetNpadJoyRightState(&mut state, &id);
        } else {
            continue;
        }
        if state.Flags & NPAD_CONNECTED != 0 {
            return Some(state.Buttons);
        }
    }
    None
}
