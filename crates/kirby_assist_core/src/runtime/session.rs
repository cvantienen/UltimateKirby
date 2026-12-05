//! Fence cached inputs across gameplay/loading transitions, even if object IDs
//! and mapper counters are reused by the next match. No native pointers here.
use std::time::{Duration, Instant};

/// Render-side fence: cached matchmaking/GO state cannot keep UI alive after
/// local fighter callbacks stop. A mapper call alone never renews this lease.
#[derive(Default)]
pub struct MenuPresence {
    /// Runtime last fighter value used by MenuPresence..
    last_fighter: Option<Instant>,
}
impl MenuPresence {
    /// Constructs a new value with the type’s initial state.
    pub const fn new() -> Self {
        Self { last_fighter: None }
    }
    /// Records the time of the latest fighter observation.
    pub fn observe(&mut self, now: Instant) {
        self.last_fighter = Some(now);
    }
    /// Clears the remembered fighter observation.
    pub fn clear(&mut self) {
        self.last_fighter = None;
    }
    /// Checks whether the last fighter observation is within the freshness window.
    pub fn fresh(&self, now: Instant) -> bool {
        self.last_fighter.is_some_and(|seen| {
            now.checked_duration_since(seen)
                .is_some_and(|age| age < Duration::from_millis(250))
        })
    }
}
/// A fresh local route starts battle scope; respawn gaps only retain an
/// already-started scope while the native manager still reports Ready-Go.
pub fn battle_scope_active(
    connected: bool,
    ready_go: Option<bool>,
    was_active: bool,
    local_route_current: bool,
) -> bool {
    connected && ready_go == Some(true) && (was_active || local_route_current)
}

/// Represents a session ticket that uniquely identifies a match session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SessionTicket(
    /// Opaque numeric identity for one match session.
    u64,
);

/// Represents the current match session, tracking readiness and epoch for session validation.
#[derive(Clone, Copy, Debug, Default)]
pub struct MatchSession {
    /// Runtime ready value used by MatchSession..
    ready: bool,
    /// Runtime epoch value used by MatchSession..
    epoch: u64,
}
impl MatchSession {
    /// Creates a new match session with default values.
    pub const fn new() -> Self {
        Self {
            ready: false,
            epoch: 0,
        }
    }
    /// Updates the match session's readiness state.
    /// # Parameters
    /// * `ready` - The new readiness state.
    pub fn update(&mut self, ready: bool) -> bool {
        let changed = self.ready != ready;
        if changed {
            self.epoch = self.epoch.wrapping_add(1);
            self.ready = ready;
        }
        changed
    }
    /// Returns the current session ticket if the match session is ready.
    pub fn ticket(self) -> Option<SessionTicket> {
        self.ready.then_some(SessionTicket(self.epoch))
    }
    /// Checks if the given session ticket is accepted by the current match session.
    /// # Parameters
    /// * `ticket` - The session ticket to check.
    pub fn accepts(self, ticket: SessionTicket) -> bool {
        self.ticket() == Some(ticket)
    }
}

#[cfg(test)]
include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/unit/runtime_session.rs"));
