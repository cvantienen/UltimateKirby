//! Legacy grab clock conversion for host fixtures that include reader sampling directly.
use crate::sampling::MatchSample;
use kirby_assist_core::shared::observations::gameplay::{MotionTiming, Opponent};

impl MatchSample {
    pub fn unresolved(&self)->u64 {self.context.unresolved_entries}
    /// Use the original grab target. An untargeted grab needs an unambiguous duel.
    pub(crate) fn opponent_clock(&self, target: Option<u32>) -> Option<Opponent> {
        let enemy = self.opponent_sample(target)?;
        let local = self.fighter(self.local, self.captured)?;
        if local.stopped
            || !local.stable_combat_pose()
            || !enemy.stable_combat_pose()
            || local.team == u64::MAX
            || enemy.team == u64::MAX
            || local.team == enemy.team
            || enemy.stopped
            || !kirby_assist_core::shared::timing::clock_known(
                enemy.motion,
                enemy.frame,
                enemy.rate,
            )
        {
            return None;
        }
        Some(Opponent {
            id: enemy.id,
            status: enemy.status,
            motion: Some(MotionTiming {
                kind: enemy.motion,
                frame: enemy.frame,
                rate: enemy.rate,
                remaining: None,
            }),
            ..Opponent::default()
        })
    }
}
