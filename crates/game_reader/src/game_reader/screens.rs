//! Non-battle updates: only version-checked mode globals and selected controller input.
//! A mode word is not evidence of a particular stock menu page.
use super::{scene, transport};
use std::sync::atomic::Ordering::Acquire;
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
struct Phase {
    session: u64,
    observed: Instant,
    value: u8,
    training: bool,
    mode: Option<scene::ModeObservation>,
}

static PHASE: std::sync::Mutex<Option<Phase>> = std::sync::Mutex::new(None);

impl Phase {
    fn current(self, session: u64, now: Instant, mode: Option<scene::ModeObservation>) -> Option<[u8; 2]> {
        if self.session != session || self.mode != mode
            || now.checked_duration_since(self.observed)? >= Duration::from_millis(150)
        {
            return None;
        }
        // The melee flag can still indicate Training after returning to the hub.
        let training = if self.value == 0 { 255 } else { self.training.into() };
        Some([self.value, training])
    }
}

#[cfg(test)]
#[test]
fn delayed_poll_and_reconnect_cannot_replay_playing() {
    let observed = Instant::now();
    let mode = Some(scene::ModeObservation { initialized: true, melee: 32, mode: 0x04040000 });
    let hub = Some(scene::ModeObservation { initialized: true, melee: 32, mode: 0x01000000 });
    let phase = Phase { session: 5, observed, value: 2, training: true, mode };
    assert_eq!(phase.current(5, observed, mode), Some([2, 1]));
    assert_eq!(phase.current(6, observed, mode), None);
    assert_eq!(phase.current(5, observed, hub), None);
    assert_eq!(phase.current(5, observed, None), None);
    assert_eq!(phase.current(5, observed + Duration::from_millis(150), mode), None);
    let missing = Phase { value: 0, mode: hub, ..phase };
    assert_eq!(missing.current(5, observed, hub), Some([0, 255]));
}

pub(crate) fn observe(session: u64, value: u8, training: bool, mode: Option<scene::ModeObservation>) {
    let observed = Instant::now();
    if let Ok(mut phase) = PHASE.try_lock() {
        if transport::session() == session && phase.is_none_or(|p| observed >= p.observed) {
            *phase = Some(Phase { session, observed, value, training, mode });
        }
    }
}

#[cfg(test)]
#[test]
fn unchanged_menus_keep_sampling_but_playing_uses_frames() {
    let mut screens = Screens::default();
    let mut sample = [0; 16];
    screens.previous = Some(sample);
    assert!(screens.scene_due(&sample));
    sample[0] = 2;
    assert!(screens.scene_due(&sample));
    screens.previous = Some(sample);
    assert!(!screens.scene_due(&sample));
    sample[3] = 32;
    assert!(screens.scene_due(&sample));
}

#[derive(Default)]
pub(super) struct Screens {
    last: Option<Instant>,
    previous: Option<[u8; 16]>,
    phase: Option<Phase>,
}
impl Screens {
    fn scene_due(&self, data: &[u8; 16]) -> bool {
        // Playing already has a per-tick frame stream. Elsewhere the scene is the sample.
        data[0] != 2 || self.previous.as_ref() != Some(data)
    }

    pub(super) fn poll(&mut self, session: u64) {
        let now = Instant::now();
        if self
            .last
            .is_some_and(|t| now.duration_since(t) < Duration::from_millis(16))
        {
            return;
        }
        self.last = Some(now);
        if let Ok(phase) = PHASE.try_lock() {
            self.phase = *phase;
        }
        let mut data = [0u8; 16];
        let mode = scene::current();
        let phase = self.phase.and_then(|p| p.current(session, Instant::now(), mode));
        data[..2].copy_from_slice(&phase.unwrap_or([0, 255]));
        data[2] = 255;
        if let Some(mode) = mode {
            data[2] = mode.initialized.into();
            data[3] = mode.melee;
            data[4..8].copy_from_slice(&mode.mode.to_le_bytes());
            data[8] |= 1;
        }
        if let Some(hid) = unsafe { super::hid::selected_hid_buttons(crate::live::PLAYER.load(Acquire)) } {
            let buttons = game_reader_api::input::menu_mapper_buttons(hid);
            data[8] |= 2;
            data[12..].copy_from_slice(&buttons.to_le_bytes());
        }
        if self.scene_due(&data) {
            if transport::publish(session, 5, 0, &data) {
                self.previous = Some(data);
            } else {
                transport::dropped();
            }
        }
    }
}
