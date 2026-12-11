//! Shared copied opponent facts used by reaction and out-of-shield policies.

/// `ESCAPE_F` is a configuration value used by the Smash runtime.
pub const ESCAPE_F: i32 = crate::fighters::native_states::ESCAPE_F;
/// `ESCAPE_B` is a configuration value used by the Smash runtime.
pub const ESCAPE_B: i32 = crate::fighters::native_states::ESCAPE_B;

/// Runtime Smash data carried by `Target`.
#[derive(Clone, Copy)]
pub struct Target {
    /// battle-object ID.
    pub id: u32,
    /// native fighter status.
    pub status: i32,
    /// Copied native ground/air situation.
    pub situation: i32,
    /// Copied native motion identity for the configurable rule clock.
    pub motion: u64,
    /// current native animation frame.
    pub frame: f32,
    /// native animation playback rate.
    pub rate: f32,
    /// world-space position.
    pub position: [f32; 2],
    pub velocity_x: f32,
    pub vulnerable_in: Option<f32>,
    pub actionable_in: Option<f32>,
}
impl Target {
    pub fn vulnerable_now(&self) -> bool {
        self.vulnerable_in.is_some_and(|v| v.is_finite() && v <= 0.)
    }
    /// Copied facts as an `Opponent`. The caller knows the actor's native
    /// situation and which recovery clock, if any, applies.
    pub(crate) fn opponent(
        &self,
        situation: i32,
        remaining: Option<f32>,
    ) -> crate::shared::observations::gameplay::Opponent {
        crate::shared::observations::gameplay::Opponent {
            id: self.id,
            status: self.status,
            situation,
            position: self.position,
            velocity: [self.velocity_x, 0.],
            motion: Some(crate::shared::observations::gameplay::MotionTiming {
                kind: self.motion,
                frame: self.frame,
                rate: self.rate,
                remaining,
            }),
            vulnerable: self.vulnerable_now(),
            vulnerable_in: self.vulnerable_in,
            ..Default::default()
        }
    }
}
