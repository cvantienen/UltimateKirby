//! Adapt host reader fixtures to the same copied clock checks used by Assist.
use crate::sampling::{FighterSample, MatchSample};
use game_reader_api::Actor;
use kirby_assist_core::{bridge::facts, shared::observations::gameplay::Opponent};

fn clock_actor(f: &FighterSample) -> Actor {
    Actor {
        present: 1,
        pose_valid: f.stable_combat_pose().into(),
        id: f.id,
        team: f.team,
        stopped: f.stopped.into(),
        status: f.status,
        motion: f.motion,
        frame: f.frame,
        rate: f.rate,
        ..Actor::default()
    }
}

impl MatchSample {
    pub fn unresolved(&self) -> u64 {
        self.context.unresolved_entries
    }

    pub(crate) fn duel_opponent_id(&self) -> Option<u32> {
        facts::opponent_id(&self.roster_ids, self.unresolved(), self.local, None)
    }

    pub(crate) fn opponent_sample(&self, target: Option<u32>) -> Option<FighterSample> {
        let id = facts::opponent_id(&self.roster_ids, self.unresolved(), self.local, target)?;
        self.fighter(id, self.captured)
    }

    pub(crate) fn opponent_clock(&self, target: Option<u32>) -> Option<Opponent> {
        let own = self.fighter(self.local, self.captured)?;
        let enemy = self.opponent_sample(target)?;
        facts::opponent_clock(&clock_actor(&own), &clock_actor(&enemy))
    }
}
