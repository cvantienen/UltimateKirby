//! Deliberate master-switch gesture. Match detection is supplied by the adapter.
use std::time::{Duration, Instant};

pub struct StatusNotice {
    pending: Option<bool>,
    shown: Option<(bool, Instant)>,
}

impl StatusNotice {
    pub const fn new() -> Self {
        Self {
            pending: None,
            shown: None,
        }
    }

    pub fn publish(&mut self, enabled: bool) {
        self.pending = Some(enabled);
    }

    // Start the lifetime only once a usable display can show the notice.
    pub fn visible(&mut self, now: Instant, lifetime: Duration) -> Option<bool> {
        if let Some(enabled) = self.pending.take() {
            self.shown = Some((enabled, now));
        }
        self.shown = self
            .shown
            .filter(|(_, shown)| now.saturating_duration_since(*shown) < lifetime);
        self.shown.map(|(enabled, _)| enabled)
    }
}

/// `CHORD` is a configuration value used by the Smash runtime.
pub const CHORD: u64 = (1 << 10) | (1 << 11);
/// `HOLD` is a configuration value used by the Smash runtime.
const HOLD: Duration = Duration::from_millis(350);
/// `RELEASE` is a configuration value used by the Smash runtime.
const RELEASE: Duration = Duration::from_millis(150);
pub const fn toggle_blocked(enabled: bool, in_match: bool) -> bool {
    !enabled && in_match
}
/// Runtime Smash data carried by `RuntimeToggle`.
pub struct RuntimeToggle {
    /// Runtime armed value used by RuntimeToggle..
    armed: bool,
    /// Runtime held since value used by RuntimeToggle..
    held_since: Option<Duration>,
    /// Runtime released since value used by RuntimeToggle..
    released_since: Option<Duration>,
    last_sample: Option<Duration>,
}
impl RuntimeToggle {
    /// Constructs a new value with the type’s initial state.
    pub const fn new() -> Self {
        Self {
            armed: true,
            held_since: None,
            released_since: None,
            last_sample: None,
        }
    }
    /// Clears the armed state and resets the hold and release timers.
    pub fn disarm(&mut self) {
        self.armed = false;
        self.held_since = None;
        self.released_since = None;
        self.last_sample = None;
    }
    /// Updates the toggle state from the current button sample and match state.
    pub fn sample(&mut self, buttons: u64, in_match: bool, now: Duration) -> bool {
        if self.last_sample.is_some_and(|last| now < last) {
            self.disarm();
        }
        self.last_sample = Some(now);
        let held = buttons & CHORD;
        if in_match {
            self.disarm();
            return false;
        }
        if held == 0 {
            self.held_since = None;
            let since = *self.released_since.get_or_insert(now);
            if now.saturating_sub(since) >= RELEASE {
                self.armed = true;
            }
            return false;
        }
        self.released_since = None;
        if !self.armed || held != CHORD {
            self.held_since = None;
            return false;
        }
        let since = *self.held_since.get_or_insert(now);
        if now.saturating_sub(since) < HOLD {
            return false;
        }
        self.disarm();
        true
    }
}
impl Default for RuntimeToggle {
    fn default() -> Self {
        Self::new()
    }
}
#[cfg(test)]
include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/unit/runtime_toggle.rs"));
