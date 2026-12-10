//! Bounded baseline snapshots and sampling accounting, independent of assistance.
use std::time::{Duration, Instant};

pub const CAPACITY: usize = 16;
pub const FRESHNESS: Duration = Duration::from_millis(35);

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
}

#[derive(Clone, Copy)]
pub struct MatchSample {
    pub generation: u64,
    pub update: u64,
    pub captured: Instant,
    pub local: u32,
    pub fighters: [Option<FighterSample>; CAPACITY],
}

impl MatchSample {
    pub fn fighter(&self, id: u32, now: Instant) -> Option<FighterSample> {
        if now.checked_duration_since(self.captured)? > FRESHNESS {
            return None;
        }
        self.fighters.iter().flatten().find(|f| f.id == id).copied()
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
        if self.latest.is_some_and(|s| {
            s.local != local
                || now
                    .checked_duration_since(s.captured)
                    .is_none_or(|age| age > FRESHNESS)
        }) {
            self.generation = self.generation.wrapping_add(1);
        }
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
            self.invalidate();
            return;
        }
        self.latest = Some(MatchSample {
            generation: self.generation,
            update: self.update,
            captured: now,
            local,
            fighters,
        });
    }
}
