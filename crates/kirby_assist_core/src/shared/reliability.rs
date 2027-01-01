//! Portable eligibility, clock provenance, and bounded action diagnostics.
use crate::assistance::controller::action_owner::Owner;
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
    GrabWait,
    InvalidReport,
    MappingMismatch,
    OwnerChanged,
    TargetChanged,
    ActionChanged,
    ProposalsInvalidated,
    StatusChanging,
    StateBusy,
    CaptureFailed,
    DuplicateObservation,
    SessionChanged,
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
    pub grab_blocked: u16,
    pub tech_reason: crate::assistance::survival::tech_input::TechReason,
    pub tech_cooldown: u16,
}

impl DecisionRecord {
    pub fn priority_lost(&self) -> u16 {
        self.proposed & !self.blocked & !self.owner.map_or(0, |owner| 1u16 << owner as u8)
    }

    /// Decode a competing proposal without growing the recording or logging in combat.
    /// No rejection is reported for the selected owner or an absent proposal.
    pub fn blocked_reason(&self, candidate: Owner) -> Option<Rejection> {
        let bit = 1u16 << candidate as u8;
        if self.owner == Some(candidate) || self.proposed & bit == 0 {
            None
        } else if self.blocked & bit != 0 {
            // A later mapping failure applies to the winner only.
            Some(match self.rejection {
                _ if self.grab_blocked & bit != 0 => Rejection::GrabWait,
                Some(Rejection::Interrupted) if self.owner.is_none() => Rejection::Interrupted,
                _ => Rejection::Ownership,
            })
        } else {
            Some(Rejection::Priority)
        }
    }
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
    fn advance(&mut self, snapshot: SnapshotId, expected: ActionPhase, next: ActionPhase) -> bool {
        if self.snapshot != Some(snapshot) || self.phase != Some(expected) {
            return false;
        }
        self.phase = Some(next);
        true
    }
    pub fn submit(&mut self, snapshot: SnapshotId) -> bool {
        self.advance(snapshot, ActionPhase::Selected, ActionPhase::Submitted)
    }
    pub fn mapped(&mut self, snapshot: SnapshotId) -> bool {
        self.advance(snapshot, ActionPhase::Submitted, ActionPhase::Mapped)
    }
    pub fn confirm(&mut self, snapshot: SnapshotId, native_confirmed: bool) -> bool {
        native_confirmed && self.advance(snapshot, ActionPhase::Mapped, ActionPhase::Confirmed)
    }
    pub fn cancel(&mut self) { self.phase = Some(ActionPhase::Cancelled); }
}

/// One session's most recent meaningful events. Idle crouch polls must not
/// erase the last conflict or turn while the player opens the Training menu.
#[derive(Clone, Copy, Debug, Default)]
pub struct TrainingDiagnostics {
    pub conflict: Option<DecisionRecord>,
    /// Most recent pre-selection waits, one entry per owner. Keep these out
    /// of the delivery ring so a long recovery cannot evict a real outcome.
    pub waits: [Option<(Owner, &'static str)>; 3],
    pub turn: Option<&'static str>,
    pub tilt: Option<&'static str>,
    pub trip: Option<&'static str>,
    pub trip_contact: Option<&'static str>,
    pub buffer_frame: Option<u16>,
    pub smash: Option<&'static str>,
}

/// Copied for the menu worker. Formatting happens after releasing the state lock.
#[derive(Clone, Copy, Debug, Default)]
pub struct AssistReport {
    pub training: TrainingDiagnostics,
    pub enabled: bool,
    pub latency: Latency,
    pub overwritten: u64,
    pub last: Option<DecisionRecord>,
    pub rejected: Option<Rejection>,
    pub skipped: u64,
    pub last_skip: Option<Rejection>,
    pub last_outcome: Option<DecisionRecord>,
    pub recent: [Option<DecisionRecord>; 4],
    pub outcomes: [u16; 3],
    pub common_rejection: Option<(Rejection, u16)>,
    pub pending_action: Option<ExpectedAction>,
    pub active_owner: Option<Owner>,
    pub mode_status: Option<&'static str>,
    /// Copied by the live adapter. No native queries from the diagnostics worker.
    pub binding_status: Option<&'static str>,
    pub sample_age_ms: Option<u64>,
}

/// Only actions with both mapped evidence and a native startup check are tracked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExpectedAction { Grab, SpotDodge, UpSpecial, DownSpecial }

/// Fixed storage; disabled tracing does not mutate the buffer or allocate.
pub struct DecisionTrace<const N: usize> {
    pub training: TrainingDiagnostics,
    enabled: bool,
    records: [Option<DecisionRecord>; N],
    // Physical ring index, invalidated when the entry is overwritten.
    last_outcome: Option<usize>,
    outcome_action: Option<ExpectedAction>,
    outcome_status: Option<i32>,
    pending: Option<(DecisionRecord, ExpectedAction)>,
    last_checked_update: u64,
    start: usize,
    len: usize,
    dropped: u64,
    skipped: u64,
    last_skip: Option<Rejection>,
}
impl<const N: usize> DecisionTrace<N> {
    pub const fn new() -> Self {
        Self { training: TrainingDiagnostics { conflict: None, waits: [None; 3], turn: None, tilt: None, trip: None,
            trip_contact: None, buffer_frame: None, smash: None },
            enabled: false, records: [None; N], last_outcome: None, outcome_action: None,
            outcome_status: None, pending: None, last_checked_update: 0, start: 0, len: 0,
            dropped: 0, skipped: 0, last_skip: None }
    }
    pub fn set_enabled(&mut self, enabled: bool) {
        if !enabled {
            self.pending = None;
            if self.enabled { self.training = TrainingDiagnostics::default(); }
        }
        self.enabled = enabled;
    }

    pub fn note_wait(&mut self, owner: Owner, reason: &'static str) {
        if !self.enabled { return; }
        let waits = &mut self.training.waits;
        let index = waits.iter().position(|entry| entry.is_some_and(|(o, _)| o == owner))
            .unwrap_or(waits.len() - 1);
        waits[..=index].rotate_right(1);
        waits[0] = Some((owner, reason));
    }

    /// A mapped request is evidence of input only. Keep its original tick and
    /// snapshot until a later observation verifies startup or the owner ends.
    pub fn expect(&mut self, record: DecisionRecord, action: ExpectedAction, mapped: bool) {
        if !self.enabled || record.phase != ActionPhase::Mapped || record.owner.is_none() {
            return;
        }
        if !mapped {
            self.finish_action(DecisionRecord {
                phase: ActionPhase::Rejected,
                rejection: Some(Rejection::MappingMismatch),
                ..record
            }, action, None);
            return;
        }
        if let Some((old, expected)) = self.pending {
            if !old.snapshot.same_session(record.snapshot) {
                self.cancel_for(Rejection::SessionChanged);
            } else {
                self.retain_owner(record.owner, record.target);
                if self.pending.is_some() && expected == action { return; }
                self.cancel_for(Rejection::ActionChanged);
            }
        }
        self.last_checked_update = record.snapshot.update;
        self.pending = Some((record, action));
    }

    pub fn cancel_pending(&mut self) {
        self.cancel_for(Rejection::ProposalsInvalidated);
    }

    fn cancel_for(&mut self, reason: Rejection) {
        if let Some((mut record, action)) = self.pending.take() {
            record.phase = ActionPhase::Cancelled;
            record.rejection = Some(reason);
            self.finish_action(record, action, None);
        }
    }

    fn finish_action(&mut self, record: DecisionRecord, action: ExpectedAction, status: Option<i32>) {
        self.push(record);
        self.outcome_action = Some(action);
        self.outcome_status = status;
    }

    pub fn observe_startup(&mut self, id: SnapshotId, kind: i32, status: i32) {
        use crate::fighters::native_states as native;
        let Some((mut record, action)) = self.pending else { return; };
        if !record.snapshot.same_session(id) {
            self.cancel_for(Rejection::SessionChanged);
            return;
        }
        let delta = id.update.wrapping_sub(self.last_checked_update);
        if delta == 0 || delta > i64::MAX as u64 { return; }
        self.last_checked_update = id.update;
        // Observation updates bound attribution, not simulation or delivery time.
        // An unrelated startup long after the request cannot confirm that input.
        if id.update.wrapping_sub(record.snapshot.update) > 24 {
            self.pending = None;
            record.phase = ActionPhase::Rejected;
            record.rejection = Some(Rejection::Unknown);
            self.finish_action(record, action, Some(status));
            return;
        }
        let confirmed = match action {
            ExpectedAction::Grab => matches!(status, native::CATCH | native::CATCH_DASH | native::CATCH_TURN),
            ExpectedAction::SpotDodge => status == native::ESCAPE,
            ExpectedAction::UpSpecial => native::up_special_status(kind, status),
            ExpectedAction::DownSpecial => status == native::status::SPECIAL_LW,
        };
        if confirmed {
            self.pending = None;
            record.phase = ActionPhase::Confirmed;
            self.finish_action(record, action, Some(status));
        }
    }

    pub fn retain_owner(&mut self, winner: Option<Owner>, target: Option<u32>) {
        let Some((record, _)) = self.pending else { return };
        if record.owner != winner {
            self.cancel_for(Rejection::OwnerChanged);
        } else if record.target != target {
            self.cancel_for(Rejection::TargetChanged);
        }
    }
    pub fn enabled(&self) -> bool { self.enabled }
    /// A refused poll may have no trustworthy snapshot to attach to a record.
    pub fn skip(&mut self, reason: Rejection) {
        if self.enabled {
            // A stale poll can precede the next observation. Losing the local
            // route or pausing instead breaks continuity with the mapped input.
            if matches!(reason, Rejection::Interrupted | Rejection::Unknown | Rejection::SessionChanged) {
                self.cancel_for(reason);
            }
            self.skipped = self.skipped.saturating_add(1);
            self.last_skip = Some(reason);
        }
    }
    pub fn push(&mut self, record: DecisionRecord) {
        if !self.enabled || record.owner.is_none() && record.proposed == 0 && record.rejection.is_none() {
            return;
        }
        let slot = if self.len == N {
            self.dropped = self.dropped.saturating_add(1);
            if N == 0 { return; }
            let slot = self.start;
            self.start = (self.start + 1) % N;
            slot
        } else {
            self.len += 1;
            self.len - 1
        };
        self.records[slot] = Some(record);
        if record.blocked != 0 || record.priority_lost() != 0 {
            self.training.conflict = Some(record);
        }
        if matches!(record.phase, ActionPhase::Confirmed | ActionPhase::Rejected | ActionPhase::Cancelled) {
            self.last_outcome = Some(slot);
            self.outcome_action = None;
            self.outcome_status = None;
        } else if self.last_outcome == Some(slot) {
            self.last_outcome = None;
        }
    }
    /// Latest retained terminal result without scanning the ring in a mapper callback.
    pub fn last_outcome(&self) -> Option<DecisionRecord> {
        self.records[self.last_outcome?]
    }
    /// Native status is present only when an observation resolved the expectation.
    pub fn outcome_details(&self) -> Option<(DecisionRecord, Option<ExpectedAction>, Option<i32>)> {
        Some((self.last_outcome()?, self.outcome_action, self.outcome_status))
    }
    pub fn skips(&self) -> (u64, Option<Rejection>) {
        (self.skipped, self.last_skip)
    }
    /// Oldest to newest. A full buffer evicts only the oldest entry.
    pub fn records(&self) -> impl DoubleEndedIterator<Item = &DecisionRecord> {
        let (tail, head) = self.records[..self.len].split_at(self.start);
        head.iter().chain(tail).flatten()
    }
    pub fn report(&self, latency: Latency) -> AssistReport {
        // Bounded scan only when the diagnostics worker requests this page.
        let mut outcomes = [0u16; 3];
        let mut recent = [None; 4];
        let mut counts = [0u16; Rejection::SessionChanged as usize + 1];
        let mut common_rejection = None;
        let mut index = 0;
        for &record in self.records().rev() {
            if let Some(reason) = record.rejection {
                let count = &mut counts[reason as usize];
                *count = count.saturating_add(1);
                if common_rejection.is_none_or(|(_, best)| *count > best) {
                    common_rejection = Some((reason, *count));
                }
            }
            let bucket = match record.phase {
                ActionPhase::Confirmed => 0,
                ActionPhase::Rejected => 1,
                ActionPhase::Cancelled => 2,
                _ => continue,
            };
            outcomes[bucket] = outcomes[bucket].saturating_add(1);
            if index < recent.len() {
                recent[index] = Some(record);
                index += 1;
            }
        }
        AssistReport {
            training: self.training,
            recent, outcomes, common_rejection,
            pending_action: self.pending.map(|(_, action)| action),
            active_owner: None,
            mode_status: None,
            binding_status: None,
            sample_age_ms: None,
            enabled: self.enabled,
            latency,
            overwritten: self.dropped,
            skipped: self.skipped,
            last_skip: self.last_skip,
            last_outcome: recent[0],
            last: self.records().rev().find(|r| r.owner.is_some() || r.proposed != 0).copied(),
            rejected: self.records().rev().find_map(|r| r.rejection),
        }
    }
    pub fn dropped(&self) -> u64 { self.dropped }
    pub fn clear(&mut self) {
        let enabled = self.enabled;
        *self = Self::new();
        self.enabled = enabled;
    }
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
