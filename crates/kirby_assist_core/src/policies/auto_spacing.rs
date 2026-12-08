//! Held, input-only spacing. Distances are root-based estimates, not hitbox edits.
use crate::fighters::native_states::situation;
use crate::shared::native_input::MAPPER_A;
use crate::shared::observations::gameplay::ControllerOutput;
use crate::shared::observations::gameplay::GameplayContext;
use crate::shared::observations::gameplay::Opponent;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Config {
    pub minimum_distance: f32,
    /// Controlled fighter kind, retained for per-fighter tuning.
    pub fighter_kind: i32,
    /// Extra distance outside the retreat threshold for incoming-threat warnings.
    pub engagement_range: f32,
    /// Conservative close-contact gap used during escape timing.
    pub engagement_height: f32,
    /// Horizontal automatic-retreat stick caps.
    pub ground_retreat_stick: f32,
    pub air_retreat_stick: f32,
    pub ground_speed: f32,
    pub air_speed: f32,
    pub escape_frames: f32,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            minimum_distance: 30.,
            fighter_kind: -1,
            engagement_range: 10.,
            engagement_height: 12.,
            ground_retreat_stick: 1.,
            air_retreat_stick: 1.,
            ground_speed: 0.49,
            air_speed: 1.,
            escape_frames: 4.,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Output {
    pub controller: ControllerOutput,
    pub right_stick: [f32; 2],
    pub attack: bool,
}

#[derive(Default)]
pub struct Spacing {
    tick: Option<i64>,
    output: Output,
}

pub fn manual_walk(stick: [f32; 2], cap: f32) -> [f32; 2] {
    let cap = if cap.is_finite() {
        cap.clamp(0., 1.)
    } else {
        0.
    };
    [
        if stick[0].is_finite() {
            stick[0].clamp(-cap, cap)
        } else {
            0.
        },
        stick[1],
    ]
}

impl Spacing {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn mapped(&mut self, _tick: i64) {}

    pub fn sample(
        &mut self,
        tick: i64,
        held: bool,
        config: Config,
        c: GameplayContext,
        target: Option<Opponent>,
    ) -> Output {
        if !held || !valid_context(config, c) {
            self.reset();
            return Output::default();
        }
        let mut out = Output::default();
        if !c.stopped && c.can_control {
            if let Some(enemy) = target.filter(valid_target) {
                let dx = enemy.position[0] - c.position[0];
                let side = if dx < 0. { -1. } else { 1. };
                let warning = c.shield_threat
                    && dx.abs() <= config.minimum_distance + config.engagement_range;
                if dx.abs() < config.minimum_distance || warning {
                    let airborne = c.situation == situation::AIR;
                    let safe = airborne || c.safe_ground[usize::from(side < 0.)];
                    let strength = if airborne {
                        config.air_retreat_stick
                    } else {
                        config.ground_retreat_stick
                    };
                    out.controller.owned = crate::shared::native_input::MAPPER_LEFT_STICK_DIRECTIONS
                        | MAPPER_A
                        | crate::shared::native_input::MAPPER_RIGHT_STICK_DIRECTIONS;
                    out.controller.stick = Some([if safe { -side * strength } else { 0. }, 0.]);
                }
            }
        }
        self.tick = Some(tick);
        self.output = out;
        out
    }
}

/// A root-distance forecast is only a retreat heuristic. The live adapter also
/// checks incoming hitbox geometry against the proposed escape velocity.
pub fn escape_velocity(config: Config, c: GameplayContext, enemy: Opponent) -> Option<[f32; 2]> {
    if !valid_context(config, c) || !valid_target(&enemy) || c.stopped || !c.can_control {
        return None;
    }
    let dx = enemy.position[0] - c.position[0];
    let side = if dx < 0. { -1. } else { 1. };
    let airborne = c.situation == situation::AIR;
    if !airborne && !c.safe_ground[usize::from(side < 0.)] {
        return None;
    }
    let strength = if airborne {
        config.air_retreat_stick
    } else {
        config.ground_retreat_stick
    };
    let speed = if airborne {
        config.air_speed
    } else {
        config.ground_speed
    } * strength;
    let horizon = config.escape_frames + c.input_delay;
    // Include turnaround/input latency before assuming full retreat speed.
    let initial_gap = dx.abs() + (side * (enemy.velocity[0] - c.velocity[0])).min(0.) * horizon;
    let escape = -side * speed;
    let separating = side * (enemy.velocity[0] - escape);
    (speed > 0. && initial_gap > config.engagement_height && separating > 0.)
        .then_some([escape, c.velocity[1]])
}

fn valid_context(config: Config, c: GameplayContext) -> bool {
    c.gameplay
        && matches!(c.situation, situation::GROUND | situation::AIR)
        && [
            config.minimum_distance,
            config.engagement_range,
            config.engagement_height,
            config.ground_speed,
            config.air_speed,
            config.escape_frames,
            c.input_delay,
        ]
        .into_iter()
        .all(|v| v.is_finite() && v >= 0.)
        && [config.ground_retreat_stick, config.air_retreat_stick]
            .into_iter()
            .all(|v| v.is_finite() && (0. ..=1.).contains(&v))
        && c.position
            .iter()
            .chain(c.velocity.iter())
            .all(|v| v.is_finite())
}

fn valid_target(e: &Opponent) -> bool {
    e.position
        .iter()
        .chain(e.velocity.iter())
        .all(|v| v.is_finite())
}

#[cfg(test)]
#[path = "../../tests/unit/policy_auto_spacing.rs"]
mod tests;
