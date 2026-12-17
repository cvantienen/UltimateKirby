//! Portable eligibility, clock provenance, and bounded action diagnostics.
use super::controller::action_owner::Owner;
use super::observations::observation::SnapshotId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rejection {
    Stale,
    Interrupted,
    Stopped,
    Unknown,
    Recovering,
    TransitionDisabled,
    ResourceUnavailable,
    Ownership,
    Priority,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Eligibility {
    pub current: bool,
    pub interrupted: bool,
    pub stopped: bool,
    pub recovery: Option<f32>,
    pub transition: Option<bool>,
    pub resource: Option<bool>,
    pub ownership: bool,
}

impl Eligibility {
    pub fn acquisition(self) -> Result<(), Rejection> {
        if !self.current { return Err(Rejection::Stale); }
        if self.interrupted { return Err(Rejection::Interrupted); }
        if self.stopped { return Err(Rejection::Stopped); }
        match self.recovery {
            Some(value) if value.is_finite() && value >= 0. => {
                if value > 0. { return Err(Rejection::Recovering); }
            }
            _ => return Err(Rejection::Unknown),
        }
        match self.transition {
            Some(true) => {},
            Some(false) => return Err(Rejection::TransitionDisabled),
            None => return Err(Rejection::Unknown),
        }
        match self.resource {
            Some(true) => {},
            Some(false) => return Err(Rejection::ResourceUnavailable),
            None => return Err(Rejection::Unknown),
        }
        if !self.ownership { return Err(Rejection::Ownership); }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ClockDomain {
    #[default]
    Unavailable,
    Motion,
    DeliveryPoll,
    Monotonic,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionPhase {
    Selected,
    Submitted,
    Mapped,
    Confirmed,
    Cancelled,
    Rejected,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecisionRecord {
    pub snapshot: SnapshotId,
    pub input_tick: i64,
    pub owner: Option<Owner>,
    pub target: Option<u32>,
    pub phase: ActionPhase,
    pub clock: ClockDomain,
    pub requested: u32,
    pub observed: u32,
    pub rejection: Option<Rejection>,
    /// Bit positions follow Owner. Eligible non-winners lost on priority.
    pub proposed: u16,
    pub blocked: u16,
    pub tech_reason: crate::shared::survival::tech_input::TechReason,
    pub tech_cooldown: u16,
}

impl DecisionRecord {
    /// Decode a competing proposal without growing the recording or logging in combat.
    /// No rejection is reported for the selected owner or an absent proposal.
    pub fn blocked_reason(&self, candidate: Owner) -> Option<Rejection> {
        let bit = 1u16 << candidate as u8;
        if self.owner == Some(candidate) || self.proposed & bit == 0 {
            None
        } else if self.blocked & bit != 0 {
            Some(self.rejection.unwrap_or(Rejection::Ownership))
        } else {
            Some(Rejection::Priority)
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClockIdentity {
    pub simulation: Option<u64>,
    pub observation: Option<SnapshotId>,
    pub delivery_poll: Option<i64>,
}

/// Confirmation requires explicit native feedback, never just mapped buttons.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActionLifecycle {
    pub phase: Option<ActionPhase>,
    pub snapshot: Option<SnapshotId>,
}
impl ActionLifecycle {
    pub fn select(&mut self, snapshot: SnapshotId) {
        self.snapshot = Some(snapshot);
        self.phase = Some(ActionPhase::Selected);
    }
    pub fn submit(&mut self, snapshot: SnapshotId) -> bool {
        if self.snapshot != Some(snapshot) || self.phase != Some(ActionPhase::Selected) { return false; }
        self.phase = Some(ActionPhase::Submitted);
        true
    }
    pub fn mapped(&mut self, snapshot: SnapshotId) -> bool {
        if self.snapshot != Some(snapshot) || self.phase != Some(ActionPhase::Submitted) { return false; }
        self.phase = Some(ActionPhase::Mapped);
        true
    }
    pub fn confirm(&mut self, snapshot: SnapshotId, native_confirmed: bool) -> bool {
        if !native_confirmed || self.snapshot != Some(snapshot) || self.phase != Some(ActionPhase::Mapped) { return false; }
        self.phase = Some(ActionPhase::Confirmed);
        true
    }
    pub fn cancel(&mut self) { self.phase = Some(ActionPhase::Cancelled); }
}

/// Fixed storage; disabled tracing does not mutate the buffer or allocate.
pub struct DecisionTrace<const N: usize> {
    enabled: bool,
    records: [Option<DecisionRecord>; N],
    len: usize,
    dropped: u64,
}
impl<const N: usize> DecisionTrace<N> {
    pub const fn new() -> Self {
        Self { enabled: false, records: [None; N], len: 0, dropped: 0 }
    }
    pub fn set_enabled(&mut self, enabled: bool) { self.enabled = enabled; }
    pub fn enabled(&self) -> bool { self.enabled }
    pub fn push(&mut self, record: DecisionRecord) {
        if !self.enabled { return; }
        if self.len == N { self.dropped = self.dropped.saturating_add(1); return; }
        self.records[self.len] = Some(record);
        self.len += 1;
    }
    pub fn records(&self) -> impl Iterator<Item = &DecisionRecord> {
        self.records[..self.len].iter().flatten()
    }
    pub fn dropped(&self) -> u64 { self.dropped }
    pub fn clear(&mut self) { self.records = [None; N]; self.len = 0; self.dropped = 0; }
}
impl<const N: usize> Default for DecisionTrace<N> {
    fn default() -> Self { Self::new() }
}

/// Added mapper-hook work in microseconds, excluding the original game mapper.
/// These counters are not simulation time or hardware certification.
#[derive(Clone, Copy, Debug, Default)]
pub struct Latency {
    pub samples: u64,
    pub total_us: u64,
    pub maximum_us: u64,
    pub over_250_us: u64,
    pub over_750_us: u64,
}
impl Latency {
    pub fn observe(&mut self, microseconds: u64) {
        self.samples = self.samples.saturating_add(1);
        self.total_us = self.total_us.saturating_add(microseconds);
        self.maximum_us = self.maximum_us.max(microseconds);
        self.over_250_us = self.over_250_us.saturating_add(u64::from(microseconds > 250));
        self.over_750_us = self.over_750_us.saturating_add(u64::from(microseconds > 750));
    }
}

#[cfg(test)]
#[path = "../../tests/unit/reliability.rs"]
mod tests;
