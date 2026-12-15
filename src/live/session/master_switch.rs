//! The master gesture stays available independently of assistance and rendering.
use super::*;
use kirby_assist_core::runtime::runtime_toggle::RuntimeToggle;

pub(super) unsafe fn selected_hid_buttons() -> Option<u64> {
    game::selected_hid_buttons(CONFIG.get()?.player_index)
}

pub(super) fn install() {
    let result = std::thread::Builder::new()
        .name("kirby-master-input".into())
        .stack_size(2 * 1024 * 1024)
        .spawn(|| {
            let clock = Instant::now();
            let mut gesture = RuntimeToggle::new();
            let mut pending = None;
            loop {
                std::thread::sleep(Duration::from_millis(16));
                unsafe {
                    MASTER_PULSE_REQUESTED.store(true, Ordering::Relaxed);
                    let elapsed = clock.elapsed();
                    // Scene ownership is published by native callbacks, never
                    // read through the fighter manager on this HID worker.
                    let buttons = selected_hid_buttons();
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
    if let Err(error) = result {
        println!("[kirby_assist] master switch: input worker failed: {error}");
        RUNTIME_ENABLED.store(false, Ordering::Release);
    }
}
