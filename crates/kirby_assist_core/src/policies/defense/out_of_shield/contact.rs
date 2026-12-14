//! Conservative contact estimates for configured inputs, not native hitbox forecasts.
use super::*;
use crate::sequence_config::{Action, Sequence};
use crate::shared::native_input::{MAPPER_A, MAPPER_B, MAPPER_R, MAPPER_X, MAPPER_Y};

#[derive(Clone, Copy, Default)]
pub(super) struct Contact {
    setup: f32,
    startup: Option<f32>,
    grab: bool,
}

impl Contact {
    pub(super) fn recipe(sequence: &Sequence, kind: i32, grab_startup: Option<f32>, input_delay: f32) -> Self {
        // Match the shared timeline's acquisition compensation, without changing
        // any authored action duration or charging input latency twice.
        let mut setup = f32::from(sequence.start_delay.saturating_sub(input_delay as u16));
        let mut airborne = false;
        for action in sequence.actions() {
            let literal = match *action {
                Action::Input { buttons, stick, frames, .. }
                | Action::OpponentInput { buttons, stick, frames } => Some((buttons, stick, [0.; 2], u16::from(frames))),
                Action::Controller { buttons, stick, cstick, frames, .. } => Some((buttons, stick, cstick, u16::from(frames))),
                Action::Tap { buttons, stick, frames, .. } => Some((buttons, stick, [0.; 2], frames)),
                Action::CStick { stick, frames } => Some((0, [0.; 2], stick, u16::from(frames))),
                _ => None,
            };
            if let Some((buttons, stick, cstick, frames)) = literal {
                if buttons & (MAPPER_X | MAPPER_Y) != 0 { airborne = true; }
                let grab = buttons & MAPPER_R != 0;
                if grab || buttons & (MAPPER_A | MAPPER_B) != 0 || cstick != [0.; 2] {
                    let startup = if grab && !airborne && buttons & (MAPPER_A | MAPPER_B) == 0
                        && stick == [0.; 2] && cstick == [0.; 2] { grab_startup }
                        else { Self::startup(kind, buttons, stick, cstick, airborne) };
                    return Self { setup, startup, grab };
                }
                if frames == 0 { return Self { setup, ..Self::default() }; }
                setup += f32::from(frames);
                continue;
            }
            setup += match *action {
                Action::Wait(frames) | Action::Drift { frames, .. } => f32::from(frames),
                // Observation-dependent movement may finish early. Its authored
                // bound is conservative; it does not predict our future speed.
                Action::Chase { frames, .. } | Action::Approach { frames, .. } => f32::from(frames),
                Action::Walk { .. } | Action::Run { .. } | Action::Face(_)
                | Action::LedgePosition { .. } => f32::from(sequence.spatial_timeout),
                Action::Empty | Action::EndFacing | Action::Range(_) => 0.,
                // A branch, check or shield wait cannot identify a unique future
                // attack. Keep the known prefix only, explicitly best effort.
                _ => return Self { setup, ..Self::default() },
            };
        }
        Self { setup, ..Self::default() }
    }

    fn startup(kind: i32, buttons: u32, stick: [f32; 2], cstick: [f32; 2], airborne: bool) -> Option<f32> {
        // Raw stick amplitude cannot distinguish tilt from smash without flick
        // history. Mixed buttons, jump setup and C-stick mode are ambiguous too.
        if airborne || cstick != [0.; 2]
            || buttons & (MAPPER_A | MAPPER_B | MAPPER_R | MAPPER_X | MAPPER_Y) != MAPPER_B {
            return None;
        }
        if stick == [0., 1.] {
            return OutOfShield::up_b_startup(kind);
        }
        let motion = if stick == [0., -1.] { "special_lw" }
            else if stick == [0.; 2] { "special_n" }
            else { return None; };
        crate::fighters::fighter_data::fighter(kind)?
            .move_for_motion(crate::shared::timing::motion_hash(motion))?
            .active.iter().map(|span| f32::from(span.first)).min_by(f32::total_cmp)
    }

    pub(super) fn horizon(self) -> f32 {
        (self.setup + self.startup.unwrap_or(0.)).max(0.001)
    }

    pub(super) fn valid(self, c: Context, context: crate::shared::observations::gameplay::GameplayContext,
        enemy: Opponent, range: f32, height: f32, elapsed: f32, emitting: bool) -> bool {
        let delay = context.input_delay;
        if !delay.is_finite() || !(0.0..=120.0).contains(&delay) { return false; }
        let setup = if emitting { 0. } else { (self.setup - elapsed).max(0.) };
        let frames = setup + self.startup.unwrap_or(0.) + delay;
        // Unknown startup is a lower-bound rejection only, never proof of a punish.
        let timing = if frames > 0. { Some(frames) } else { None };
        let feasible = if frames <= 120. { simple::timing_feasible(enemy, timing) } else {
            enemy.vulnerable_in.is_none_or(|first| first.is_finite() && first >= 0. && frames >= first)
                && (simple::catch_opportunity(enemy) || enemy.actionable_in.is_none_or(|last| {
                    last.is_finite() && last >= 0. && frames < last
                }))
        };
        feasible
            && enemy.vulnerable
            && automatic_shield_target_status(enemy.status)
            && (!self.grab || automatic_grab_target_status_with_shield(enemy.status, true))
            && target_within_range(c.position, enemy.position, range, height)
            && simple::projected_within_range(c, context, enemy, range, height, frames)
            && (!self.grab || c.facing.is_finite() && c.facing.abs() >= 0.5
                && (enemy.position[0] - c.position[0]) * c.facing > 0.
                && (enemy.position[0] - c.position[0]
                    + (enemy.velocity[0] - context.velocity[0]) * frames) * c.facing > 0.)
    }
}
