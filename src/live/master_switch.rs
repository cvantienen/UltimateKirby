//! The master gesture stays available independently of assistance and rendering.
use super::*;
use kirby_assist_core::shared::native_input::HANDHELD_NPAD_ID;
use kirby_assist_core::runtime::runtime_toggle::RuntimeToggle;

const NPAD_STYLE_FULL_KEY: u32 = 0x1;
const NPAD_STYLE_HANDHELD: u32 = 0x2;
const NPAD_STYLE_JOY_DUAL: u32 = 0x4;
const NPAD_STYLE_JOY_LEFT: u32 = 0x8;
const NPAD_STYLE_JOY_RIGHT: u32 = 0x10;
const NPAD_STYLE_GAMECUBE: u32 = 0x20;

pub(super) unsafe fn selected_hid_buttons() -> Option<u64> {
    let player = CONFIG.get()?.player_index;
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
            return Some(state.Buttons);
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
        return Some(state.Buttons);
    }
    None
}

pub(super) fn install() {
    let result = std::thread::Builder::new()
        .name("kirby-master-input".into())
        .stack_size(2 * 1024 * 1024)
        .spawn(|| {
            let clock = Instant::now();
            let mut gesture = RuntimeToggle::new();
            let mut last_probe = u64::MAX;
            let mut pending = None;
            loop {
                std::thread::sleep(Duration::from_millis(16));
                unsafe {
                    MASTER_PULSE_REQUESTED.store(true, Ordering::Relaxed);
                    let elapsed = clock.elapsed();
                    let probe = (elapsed.as_millis() / 250) as u64;
                    let buttons = selected_hid_buttons();
                    if probe != last_probe
                        || buttons.is_some_and(|b| {
                            b & kirby_assist_core::runtime::runtime_toggle::CHORD
                                == kirby_assist_core::runtime::runtime_toggle::CHORD
                        })
                    {
                        refresh_master_match_lock(observations::battle_menu_ready_go());
                        last_probe = probe;
                    }
                    if let Some(buttons) = buttons {
                        let enabled = RUNTIME_ENABLED.load(Ordering::Acquire);
                        let blocked = kirby_assist_core::runtime::runtime_toggle::toggle_blocked(
                            enabled,
                            MASTER_IN_MATCH.load(Ordering::Acquire),
                        );
                        if gesture.sample(buttons, blocked, elapsed) {
                            pending = Some(!enabled);
                        }
                    } else {
                        gesture.disarm();
                        pending = None;
                    }
                    if let Some(enabled) = pending {
                        if runtime::set_runtime_enabled(enabled) {
                            pending = None;
                        }
                    }
                }
            }
        });
    if result.is_err() {
        runtime::set_runtime_enabled(false);
    }
}
