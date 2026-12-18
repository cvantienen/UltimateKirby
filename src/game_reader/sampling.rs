//! Bounded baseline snapshots and sampling accounting, independent of assistance.
use std::time::Instant;

pub(crate) fn target_vulnerability(whole: i32, total: u64) -> Option<bool> {
    ((0..=3).contains(&whole) && total <= 3).then_some(whole == 0 && total == 0)
}

pub const CAPACITY: usize = 16;
pub use kirby_assist_core::shared::observations::observation::SNAPSHOT_LIFETIME as FRESHNESS;

pub const OBSERVED_TRANSITIONS: [i32; 16] = {
    use kirby_assist_core::fighters::native_states::transition_terms as t;
    [t::PASSIVE, t::PASSIVE_FB, t::PASSIVE_WALL, t::PASSIVE_CEIL,
     t::CONT_ESCAPE_AIR, t::CONT_ESCAPE, t::CONT_GUARD_ON, t::CONT_CATCH,
     t::CONT_JUMP_SQUAT, t::CONT_JUMP_SQUAT_BUTTON, t::CONT_SPECIAL_HI,
     t::CONT_SPECIAL_LW, t::CONT_ATTACK_S3, t::CONT_ATTACK_HI3,
     t::CONT_ATTACK_LW3, t::CONT_ATTACK_AIR]
};

#[derive(Clone, Copy, Debug, Default)]
pub struct ShieldHealth {
    pub current: f32,
    pub maximum: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct JumpCounts {
    pub used: i32,
    pub maximum: i32,
}

impl JumpCounts {
    pub fn remaining(self) -> i32 {
        self.maximum - self.used
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SurfaceContact {
    pub position: [f32; 2],
    pub normal: [f32; 2],
    pub material: u64,
}

pub use kirby_assist_core::shared::observations::projectiles::ObjectInformation as ObjectSample;

#[derive(Clone, Copy, Debug, Default)]
pub struct BattleContext {
    pub entry_id: i32,
    pub position_z: f32,
    pub scale: f32,
    pub motion_end: f32,
    pub cancel_enabled: bool,
    pub passable_ground: bool,
    pub infliction_hit: bool,
    /// Native attack slots 0..8; not an exhaustive hitbox geometry snapshot.
    pub active_attacks: u16,
    pub capture_targets: [Option<u32>; 2],
    pub dead_area: i32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct AdditionalFighterFacts {
    pub shield: Option<ShieldHealth>,
    pub jumps: Option<JumpCounts>,
    /// Native down, left, right, and up contact flags; not predicted contacts.
    pub ground_contact: [bool; 4],
    /// Native whole-body hit status; not individual hurtbox coverage.
    pub hit_status: Option<i32>,
    pub transitions: [bool; 16],
    pub battle: Option<BattleContext>,
    pub surfaces: [Option<SurfaceContact>; 4],
}

#[derive(Clone, Copy, Debug)]
pub struct FighterSample {
    pub id: u32,
    pub kind: i32,
    pub team: u64,
    pub status: i32,
    pub previous_status: i32,
    pub situation: i32,
    pub motion: u64,
    pub frame: f32,
    pub rate: f32,
    pub position: [f32; 2],
    pub facing: f32,
    pub velocity: [f32; 2],
    pub damage: f32,
    pub stopped: bool,
    pub damage_stop: bool,
    pub capture: bool,
    pub capture_links: [bool; 2],
    pub hitstop: Option<u64>,
    pub reaction: Option<f32>,
    pub shield_stun: Option<i32>,
    pub additional: AdditionalFighterFacts,
    pub stocks: Option<u64>,
}

pub(super) fn is_lifecycle_status(value: i32) -> bool {
    use kirby_assist_core::fighters::native_states::status;
    matches!(value, status::DEAD | status::REBIRTH | status::STANDBY)
        || (status::ENTRY..=status::LOSE).contains(&value)
}

impl FighterSample {
    pub(crate) fn has_combat_state(&self) -> bool {
        use kirby_assist_core::fighters::native_states::situation;
        self.status >= 0
            && matches!(self.situation, situation::GROUND | situation::CLIFF | situation::AIR)
            && !is_lifecycle_status(self.status)
    }

    pub(super) fn identity_only(id: u32, kind: i32, status: i32) -> Self {
        Self {
            id,
            kind,
            status,
            previous_status: status,
            situation: kirby_assist_core::fighters::native_states::situation::UNAVAILABLE,
            team: 0,
            motion: 0,
            frame: 0.,
            rate: 0.,
            position: [0.; 2],
            facing: 0.,
            velocity: [0.; 2],
            damage: 0.,
            stopped: false,
            damage_stop: false,
            capture: false,
            capture_links: [false; 2],
            hitstop: None,
            reaction: None,
            shield_stun: None,
            additional: AdditionalFighterFacts::default(),
            stocks: None,
        }
    }

    pub fn transition(&self, term: i32) -> Option<bool> {
        OBSERVED_TRANSITIONS.iter().position(|observed| *observed == term)
            .map(|index| self.additional.transitions[index])
    }
}

#[derive(Clone, Copy)]
pub struct MatchSample {
    pub generation: u64,
    pub update: u64,
    pub captured: Instant,
    pub local: u32,
    pub stage_id: Option<i32>,
    pub roster_ids: [Option<u32>; CAPACITY],
    pub fighters: [Option<FighterSample>; CAPACITY],
}

impl MatchSample {
    /// An unspecified target is unambiguous only in a duel.
    pub(crate) fn opponent_sample(&self, target: Option<u32>) -> Option<&FighterSample> {
        let id = target.or_else(|| self.duel_opponent_id())?;
        let unique = |actor| self.roster_ids.iter().filter(|&&entry| entry == Some(actor)).count() == 1;
        if id == self.local || !unique(self.local) || !unique(id) {
            return None;
        }
        self.fighter_ref(id, self.captured)
    }

    fn duel_opponent_id(&self) -> Option<u32> {
        let mut ids = self.roster_ids.iter().flatten().copied();
        let first = ids.next()?;
        let second = ids.next()?;
        if ids.next().is_some() || first == second {
            return None;
        }
        let opponent = if first == self.local {
            second
        } else if second == self.local {
            first
        } else {
            return None;
        };
        Some(opponent)
    }

    pub fn identity(&self) -> kirby_assist_core::shared::observations::observation::SnapshotId {
        kirby_assist_core::shared::observations::observation::SnapshotId {
            generation: self.generation,
            update: self.update,
            local: self.local,
        }
    }

    pub fn stamp(&self) -> kirby_assist_core::shared::observations::observation::SnapshotStamp {
        kirby_assist_core::shared::observations::observation::SnapshotStamp {
            id: self.identity(),
            captured: self.captured,
        }
    }

    pub fn roster(&self, now: Instant) -> Option<[Option<u32>; CAPACITY]> {
        if !self.stamp().fresh_at(now) {
            return None;
        }
        Some(self.roster_ids)
    }

    /// Candidates with usable combat state. The full roster still supplies
    /// lifecycle identities for resets and independent battle recording.
    pub(crate) fn combat_roster(&self, now: Instant) -> Option<[Option<u32>; CAPACITY]> {
        let mut roster = self.roster(now)?;
        if !roster.contains(&Some(self.local)) { return None; }
        for (id, fighter) in roster.iter_mut().zip(&self.fighters) {
            *id = id.filter(|&id| {
                fighter.is_some_and(|fighter| fighter.id == id && fighter.has_combat_state())
            });
        }
        Some(roster)
    }

    /// Use the original grab target. An untargeted grab needs an unambiguous duel.
    pub(crate) fn opponent_clock(
        &self,
        target: Option<u32>,
    ) -> Option<kirby_assist_core::shared::observations::gameplay::Opponent> {
        use kirby_assist_core::shared::observations::gameplay::{MotionTiming, Opponent};

        let enemy = self.opponent_sample(target)?;
        let local = self.fighter_ref(self.local, self.captured)?;
        if local.stopped
            || !local.has_combat_state()
            || !enemy.has_combat_state()
            || local.team == u64::MAX
            || enemy.team == u64::MAX
            || local.team == enemy.team
            || enemy.stopped
            || !kirby_assist_core::shared::timing::clock_known(enemy.motion, enemy.frame, enemy.rate)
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

    pub fn fighter(&self, id: u32, now: Instant) -> Option<FighterSample> {
        self.fighter_ref(id, now).copied()
    }

    pub(super) fn fighter_ref(&self, id: u32, now: Instant) -> Option<&FighterSample> {
        if !self.stamp().fresh_at(now) {
            return None;
        }
        self.fighters.iter().flatten().find(|f| f.id == id)
    }
}

#[derive(Default, Clone, Copy)]
pub struct Metrics {
    pub passes: u64,
    pub rejected: u64,
    pub missing: u64,
    pub sampled: u64,
}

pub trait Source {
    fn fighter(&mut self, id: u32) -> Option<FighterSample>;
}

pub struct Sampler {
    generation: u64,
    update: u64,
    pub latest: Option<MatchSample>,
    pub metrics: Metrics,
}

impl Sampler {
    pub const fn new() -> Self {
        Self {
            generation: 0,
            update: 0,
            latest: None,
            metrics: Metrics {
                passes: 0,
                rejected: 0,
                missing: 0,
                sampled: 0,
            },
        }
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn suspend(&mut self) {
        self.latest = None;
        self.metrics.rejected = self.metrics.rejected.saturating_add(1);
    }

    pub fn invalidate(&mut self) {
        self.latest = None;
        self.generation = self.generation.wrapping_add(1);
        self.metrics.rejected = self.metrics.rejected.saturating_add(1);
    }

    pub fn collect(
        &mut self,
        local: u32,
        ids: [Option<u32>; CAPACITY],
        source: &mut impl Source,
        now: Instant,
    ) {
        self.latest = None;
        self.update = self.update.wrapping_add(1);
        self.metrics.passes = self.metrics.passes.saturating_add(1);
        let mut fighters = [None; CAPACITY];
        for (i, id) in ids.into_iter().enumerate() {
            let Some(id) = id else { continue };
            if ids[..i].contains(&Some(id)) {
                continue;
            }
            fighters[i] = source.fighter(id).filter(|f| f.id == id);
            if fighters[i].is_some() {
                self.metrics.sampled = self.metrics.sampled.saturating_add(1);
            } else {
                self.metrics.missing = self.metrics.missing.saturating_add(1);
            }
        }
        if !fighters.iter().flatten().any(|f| f.id == local) {
            self.metrics.rejected = self.metrics.rejected.saturating_add(1);
        }
        self.latest = Some(MatchSample {
            generation: self.generation,
            update: self.update,
            captured: now,
            local,
            stage_id: None,
            roster_ids: std::array::from_fn(|i| {
                ids[i].filter(|id| !ids[..i].contains(&Some(*id)))
            }),
            fighters,
        });
    }
}

/// Conservative status categories, not action readiness or an exhaustive state model.
/// False means no match in the verified category, not that the fighter can act.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StatusFacts {
    /// Song/sleep reactions, including their entry and waking phases.
    pub sleeping: bool,
    /// Only the verified BURY status; other bury phases are not inferred.
    pub buried: bool,
    /// Shield-break dizzy entry, loop and exit, not general hitstun.
    pub stunned: bool,
    /// The DOWN family, including get-ups and damage while downed.
    pub knockdown: bool,
    pub getup: bool,
    /// Ledge attack, climb, roll and jump phases, excluding catch/hang.
    pub ledge_recovery: bool,
    /// FALL_SPECIAL only; landing lag is not classified as falling.
    pub special_fall: bool,
    /// Generic specials plus verified kind-specific up-special continuations only.
    pub special: bool,
    pub up_special: bool,
}

impl FighterSample {
    /// Interpret copied kind/status values without reading or changing native state.
    pub fn status_facts(&self) -> StatusFacts {
        use kirby_assist_core::fighters::native_states::{self, status};

        let current = self.status;
        let up_special = native_states::up_special_status(self.kind, current);
        StatusFacts {
            sleeping: (status::DAMAGE_SONG_START..=status::DAMAGE_SONG_END).contains(&current)
                || (status::DAMAGE_SLEEP_START..=status::SLEEP_END).contains(&current),
            buried: current == status::BURY,
            stunned: (status::FURAFURA_STAND..=status::FURAFURA_END).contains(&current),
            knockdown: (status::DOWN..=status::DOWN_REFLECT_LR).contains(&current),
            getup: (status::DOWN_STAND..=status::DOWN_STAND_ATTACK).contains(&current),
            ledge_recovery: (status::CLIFF_ATTACK..=status::CLIFF_JUMP3).contains(&current),
            special_fall: current == status::FALL_SPECIAL,
            special: (status::SPECIAL_N..=status::SPECIAL_LW).contains(&current) || up_special,
            up_special,
        }
    }
}
