//! Worker-side mode, menu module and local controller observations.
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
    fn current(
        self,
        session: u64,
        now: Instant,
        mode: Option<scene::ModeObservation>,
    ) -> Option<[u8; 2]> {
        if self.session != session
            || self.mode != mode
            || now.checked_duration_since(self.observed)? >= Duration::from_millis(150)
        {
            return None;
        }
        // The melee flag can still indicate Training after returning to the hub.
        let training = if self.value == 0 {
            255
        } else {
            self.training.into()
        };
        Some([self.value, training])
    }
}

#[cfg(test)]
#[test]
fn delayed_poll_and_reconnect_cannot_replay_playing() {
    let observed = Instant::now();
    let mode = Some(scene::ModeObservation {
        initialized: true,
        melee: 32,
        mode: 0x04040000,
    });
    let hub = Some(scene::ModeObservation {
        initialized: true,
        melee: 32,
        mode: 0x01000000,
    });
    let phase = Phase {
        session: 5,
        observed,
        value: 2,
        training: true,
        mode,
    };
    assert_eq!(phase.current(5, observed, mode), Some([2, 1]));
    assert_eq!(phase.current(6, observed, mode), None);
    assert_eq!(phase.current(5, observed, hub), None);
    assert_eq!(phase.current(5, observed, None), None);
    assert_eq!(
        phase.current(5, observed + Duration::from_millis(150), mode),
        None
    );
    let missing = Phase {
        value: 0,
        mode: hub,
        ..phase
    };
    assert_eq!(missing.current(5, observed, hub), Some([0, 255]));
}

pub(crate) fn observe(
    session: u64,
    value: u8,
    training: bool,
    mode: Option<scene::ModeObservation>,
) {
    let observed = Instant::now();
    if let Ok(mut phase) = PHASE.try_lock() {
        if transport::session() == session && phase.is_none_or(|p| observed >= p.observed) {
            *phase = Some(Phase {
                session,
                observed,
                value,
                training,
                mode,
            });
        }
    }
}

#[cfg(test)]
#[test]
fn unchanged_menus_keep_sampling_but_playing_uses_frames() {
    let mut screens = Screens::default();
    let mut sample = [0; SCENE_SIZE];
    screens.previous = Some(sample);
    assert!(screens.scene_due(&sample));
    sample[0] = 2;
    assert!(screens.scene_due(&sample));
    screens.previous = Some(sample);
    assert!(!screens.scene_due(&sample));
    sample[3] = 32;
    assert!(screens.scene_due(&sample));
}

const SCENE_SIZE: usize = 88;

fn add_inputs(data: &mut [u8; SCENE_SIZE], selected: u32, pads: [Option<u64>; 8]) {
    data[16] = 1;
    data[17] = selected as u8;
    for (i, pad) in pads.into_iter().enumerate() {
        let Some(hid) = pad else { continue };
        let buttons = game_reader_api::input::menu_mapper_buttons(hid).to_le_bytes();
        data[18] |= 1 << i;
        data[20 + i * 4..24 + i * 4].copy_from_slice(&buttons);
        if i as u32 == selected {
            data[8] |= 2;
            data[12..16].copy_from_slice(&buttons);
        }
    }
}

#[test]
fn menu_inputs_distinguish_missing_selected_pad_from_neutral_and_other_players() {
    let mut pads = [None; 8];
    pads[0] = Some(0);
    pads[7] = Some(game_reader_api::input::HID_PLUS);
    let mut sample = [0; SCENE_SIZE];
    add_inputs(&mut sample, 1, pads);
    assert_eq!(sample[18], 0x81);
    assert_eq!(sample[8] & 2, 0);
    assert_ne!(&sample[48..52], &[0; 4]);
    let mut selected = [0; SCENE_SIZE];
    add_inputs(&mut selected, 7, pads);
    assert_eq!(selected[8] & 2, 2);
    assert_eq!(&selected[12..16], &sample[48..52]);
}

#[derive(Default)]
pub(super) struct Screens {
    last: Option<Instant>,
    previous: Option<[u8; SCENE_SIZE]>,
    phase: Option<Phase>,
}
impl Screens {
    fn scene_due(&self, data: &[u8; SCENE_SIZE]) -> bool {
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
        let mut data = [0u8; SCENE_SIZE];
        let mode = scene::current();
        let phase = self
            .phase
            .and_then(|p| p.current(session, Instant::now(), mode));
        data[..2].copy_from_slice(&phase.unwrap_or([0, 255]));
        data[2] = 255;
        if let Some(mode) = mode {
            data[2] = mode.initialized.into();
            data[3] = mode.melee;
            data[4..8].copy_from_slice(&mode.mode.to_le_bytes());
            data[8] |= 1;
        }
        let selected = crate::live::PLAYER.load(Acquire);
        let pads = std::array::from_fn(|i| unsafe { super::hid::selected_hid_buttons(i as u32) });
        add_inputs(&mut data, selected, pads);
        data[19] = match (mode, phase) {
            (None, _) => 1,
            (Some(m), _) if !m.initialized => 2,
            (_, None) => 3,
            (_, Some([0, _])) => 4,
            _ => 0,
        };
        if let Some(mode) = mode {
            data[19] |= mode.context_id(data[0], data[1]) << 4;
        }
        if let Some((sequence, name)) = scene::menu_load() {
            data[52..56].copy_from_slice(&sequence.to_le_bytes());
            data[56..].copy_from_slice(&name);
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
