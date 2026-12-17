//! Read-only controller observations bracketing one native mapper call.
use super::controller::{self, MappedInputs};
use std::{ffi::c_void, time::Instant};

pub(crate) unsafe fn begin(
    wrapper: *mut c_void,
    index: i32,
    output: *const c_void,
) -> RecordingLease {
    let baseline = super::recording_pulse(true);
    let fence = super::recording_packet_fence();
    let physical = fence
        .and_then(|_| controller::local_controller(wrapper, index))
        .filter(|controller| controller::connected(*controller) != 0)
        .map(|controller| {
            (
                Instant::now(),
                super::recording::ControllerState {
                    buttons: controller::trace(controller).held as u64,
                    sticks: [
                        (*controller).left_stick_x,
                        (*controller).left_stick_y,
                        (*controller).right_stick_x,
                        (*controller).right_stick_y,
                    ],
                    triggers: [(*controller).left_trigger, (*controller).right_trigger],
                },
            )
        });
    RecordingLease {
        baseline,
        index,
        output,
        physical,
        fence,
    }
}

pub(crate) fn mapped_state(mapped: MappedInputs) -> super::recording::ControllerState {
    super::recording::ControllerState {
        buttons: mapped.buttons as u64,
        sticks: [
            mapped.left_x as f32,
            mapped.left_y as f32,
            mapped.right_x as f32,
            mapped.right_y as f32,
        ],
        triggers: [0.; 2],
    }
}

/// Copies final mapper output after the native mapper has returned.
pub(crate) struct RecordingLease {
    pub(crate) baseline: Option<(super::sampling::MatchSample, u32)>,
    index: i32,
    output: *const c_void,
    physical: Option<(Instant, super::recording::ControllerState)>,
    fence: Option<(u64, u64)>,
}

impl Drop for RecordingLease {
    fn drop(&mut self) {
        let Some(((captured, physical), fence)) = self.physical.zip(self.fence) else {
            return;
        };
        if super::recording_packet_fence() != Some(fence)
            || !physical
                .sticks
                .into_iter()
                .chain(physical.triggers)
                .all(f32::is_finite)
        {
            super::local_packet_dropped();
            return;
        }
        let mapped = (!std::thread::panicking()
            && !self.output.is_null()
            && self.output.cast::<MappedInputs>().is_aligned())
        .then(|| mapped_state(unsafe { controller::mapped_inputs(self.output) }));
        super::local_packet(super::LocalPacket {
            fence,
            observation: super::recording::ControllerObservation {
                detached: true,
                mapped_captured: mapped.map(|_| Instant::now()),
                index: self.index,
                object: 0,
                update: 0,
                captured,
                current: false,
                physical: Some(physical),
                mapped,
            },
        });
    }
}
