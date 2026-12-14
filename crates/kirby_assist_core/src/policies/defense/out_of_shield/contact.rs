//! Conservative contact estimates for configured inputs, not native hitbox forecasts.
use super::*;
pub(super) use crate::policies::opening::Contact;

impl Contact {
    pub(super) fn horizon(self) -> f32 {
        (self.setup + self.startup.unwrap_or(0.)).max(0.001)
    }

    pub(super) fn valid(self, c: Context, context: crate::shared::observations::gameplay::GameplayContext,
        enemy: Opponent, range: f32, height: f32, elapsed: f32, emitting: bool) -> bool {
        let delay = context.input_delay;
        if !delay.is_finite() || !(0.0..=120.0).contains(&delay) { return false; }
        let setup = if emitting { 0. } else { (self.setup - elapsed).max(0.) };
        let frames = setup + self.startup.unwrap_or(0.) + delay;
        let feasible = self.within_opening(enemy, delay, elapsed, emitting);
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
