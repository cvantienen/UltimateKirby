//! Held, input-only spacing. Distances are root-based estimates, not hitbox edits.
use crate::{
    gameplay::{ControllerOutput, GameplayContext, Opponent},
    native_input::{GAMEPLAY_BUTTONS, MAPPER_A, SEQUENCE_JUMP_BUTTONS},
    native_states::situation,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Config {
    pub minimum_distance: f32,
    /// Retained configuration identity; move selection is fighter-independent.
    pub fighter_kind: i32,
    pub engagement_range: f32,
    pub engagement_height: f32,
    /// Horizontal automatic-retreat stick caps; attack selection remains uncapped.
    pub ground_retreat_stick: f32,
    pub air_retreat_stick: f32,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            minimum_distance: 15.,
            fighter_kind: -1,
            engagement_range: 20.,
            engagement_height: 12.,
            ground_retreat_stick: 1.,
            air_retreat_stick: 1.,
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
    delivered_tick: Option<i64>,
    release_tick: Option<i64>,
    last_direction: Option<(u32, [f32; 2])>,
}

pub fn manual_walk(stick: [f32; 2], cap: f32) -> [f32; 2] {
    let cap = if cap.is_finite() { cap.clamp(0., 1.) } else { 0. };
    [if stick[0].is_finite() { stick[0].clamp(-cap, cap) } else { 0. }, stick[1]]
}

impl Spacing {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn mapped(&mut self, tick: i64) {
        if self.tick == Some(tick) && self.output.attack {
            self.delivered_tick = Some(tick);
        }
    }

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
        if self.tick.is_some_and(|previous| tick < previous) {
            self.reset();
        }
        self.tick = Some(tick);
        let Some(enemy) = target.filter(valid_target) else {
            self.output = Output::default();
            self.last_direction = None;
            return self.output;
        };
        let dx = enemy.position[0] - c.position[0];
        let dy = enemy.position[1] - c.position[1];
        let side = if dx < 0. { -1. } else { 1. };
        let airborne = c.situation == situation::AIR;
        let magnitude = dx.abs().max(dy.abs());
        if magnitude > 0.001 {
            self.last_direction = Some((enemy.id, [dx / magnitude, dy / magnitude]));
        } else if self.last_direction.is_some_and(|(id, _)| id != enemy.id) {
            self.last_direction = None;
        }
        let direction = self.last_direction.map_or([0.; 2], |(_, direction)| direction);
        let attack_range = config.engagement_range > 0.
            && dx.abs() <= config.engagement_range && dy.abs() <= config.engagement_height;
        let mut out = Output::default();
        if attack_range {
            out.controller.owned = GAMEPLAY_BUTTONS & !SEQUENCE_JUMP_BUTTONS
                | crate::native_input::MAPPER_LEFT_STICK_DIRECTIONS
                | crate::native_input::MAPPER_RIGHT_STICK_DIRECTIONS;
            out.controller.stick = Some([0.; 2]);
            // Each delivered press gets one observed release frame, even when
            // the game rejects it. Duplicate mapper polls cannot spend the edge.
            if !c.stopped && self.delivered_tick.is_some_and(|last| tick > last)
                && self.release_tick.map_or(true, |release| release < self.delivered_tick.unwrap())
            {
                self.release_tick = Some(tick);
            }
            let release = self.release_tick == Some(tick);
            if !c.stopped && !release {
                out.attack = true;
                out.right_stick = direction;
                out.controller.requested = if direction == [0.; 2] {
                    MAPPER_A
                } else {
                    let horizontal = if direction[0] > 0.5 { crate::native_input::MAPPER_RIGHT_STICK_RIGHT }
                        else if direction[0] < -0.5 { crate::native_input::MAPPER_RIGHT_STICK_LEFT } else { 0 };
                    let vertical = if direction[1] > 0.5 { crate::native_input::MAPPER_RIGHT_STICK_UP }
                        else if direction[1] < -0.5 { crate::native_input::MAPPER_RIGHT_STICK_DOWN } else { 0 };
                    horizontal | vertical
                };
            }
        } else if dx.abs() < config.minimum_distance {
            let strength = if airborne { config.air_retreat_stick } else { config.ground_retreat_stick };
            out.controller.owned = crate::native_input::MAPPER_LEFT_STICK_DIRECTIONS;
            out.controller.stick = Some([-side * strength, 0.]);
        }
        self.output = out;
        out
    }
}

fn valid_context(config: Config, c: GameplayContext) -> bool {
    c.gameplay
        && matches!(c.situation, situation::GROUND | situation::AIR)
        && [config.minimum_distance, config.engagement_range, config.engagement_height]
            .into_iter().all(|v| v.is_finite() && v >= 0.)
        && [config.ground_retreat_stick, config.air_retreat_stick]
            .into_iter().all(|v| v.is_finite() && (0. ..=1.).contains(&v))
        && c.position.iter().all(|v| v.is_finite())
}

fn valid_target(e: &Opponent) -> bool {
    e.position.iter().all(|v| v.is_finite())
}

#[cfg(test)]
#[path = "../../tests/unit/policy_auto_spacing.rs"]
mod tests;
