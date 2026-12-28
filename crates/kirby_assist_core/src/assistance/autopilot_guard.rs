//! Live hitbox sweeps and guard input timing.

use crate::shared::observations::gameplay;

/// Contact predictions are estimates. Proximity warnings alone never start guard.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum IncomingAssessment {
    Clear,
    ObservedGeometry {
        source: Option<u32>,
        time: Option<f32>,
        hit: bool,
    },
    PredictedStrike {
        source: u32,
        time: f32,
    },
    CatalogEstimate {
        source: Option<u32>,
        time: Option<f32>,
    },
    WarningOnly {
        source: Option<u32>,
        requires_guard: bool,
    },
}

impl IncomingAssessment {
    /// Prefer measured contacts, then earliest arrival and lowest known source ID.
    pub fn merge(self, candidate: Self) -> Self {
        let rank = |value: Self| match value {
            Self::ObservedGeometry { source, time: Some(time), hit: true }
                if time.is_finite() && time >= 0. => (4, -time, source.map(std::cmp::Reverse)),
            value if value.requires_guard() => (2, 0., None),
            Self::ObservedGeometry { .. } => (1, 0., None),
            _ => (0, 0., None),
        };
        if rank(candidate) > rank(self) {
            candidate
        } else {
            self
        }
    }

    /// Allow four frames plus delivery delay. Root proximity alone never starts guard.
    pub fn imminent(self, delay: f32) -> bool {
        self.contact_within(delay, 4.)
    }

    /// Only measured contacts can trigger a timed response.
    pub fn contact_within(self, delay: f32, lead: f32) -> bool {
        (0.0..=MAX_DEFENSE_DELAY).contains(&delay)
            && (0.0..=120.).contains(&lead)
            && matches!(self, Self::ObservedGeometry { hit: true, time: Some(t), .. }
                if (0.0..=delay + lead).contains(&t))
    }

    pub const fn requires_guard(self) -> bool {
        match self {
            Self::Clear => false,
            Self::ObservedGeometry { hit, .. } => hit,
            Self::PredictedStrike { .. } | Self::CatalogEstimate { .. } => false,
            Self::WarningOnly { requires_guard, .. } => requires_guard,
        }
    }

    pub const fn source(self) -> Option<u32> {
        match self {
            Self::Clear => None,
            Self::PredictedStrike { source, .. } => Some(source),
            Self::ObservedGeometry { source, .. }
            | Self::CatalogEstimate { source, .. }
            | Self::WarningOnly { source, .. } => source,
        }
    }

    pub fn contact(self) -> Option<gameplay::ContactEstimate> {
        use crate::shared::observations::gameplay::{ContactConfidence, ContactEstimate};
        match self {
            Self::ObservedGeometry {
                time: Some(time),
                hit: true,
                ..
            } => ContactEstimate::new(time, ContactConfidence::ObservedGeometry),
            _ => None,
        }
    }
}

pub use crate::shared::observations::projectile_geometry::Hitbox;
use crate::shared::observations::{
    projectile_geometry::{body_contact, BodyBounds},
    trajectory::Motion,
};

#[derive(Clone, Copy, PartialEq)]
pub struct CounterMove {
    pub source: u32,
    pub kind: i32,
    pub status: i32,
    pub motion: u64,
    pub facing: f32,
    pub scale: f32,
    pub situation: i32,
    pub defender_situation: i32,
}

pub struct CounterSample {
    pub key: CounterMove,
    pub first: f32,
    pub frame: f32,
    pub root: Motion,
    pub depth: f32,
    pub hits: Vec<Hitbox>,
}

#[derive(Default)]
pub struct CounterFrame {
    pub defender: Option<(Motion, BodyBounds)>,
    pub attacks: Vec<CounterSample>,
}

// Lucina's defensive startup is frame six, not the retaliatory hit's frame four.
const COUNTER_STARTUP: f32 = 6.;
const COUNTER_LAST: f32 = COUNTER_STARTUP + 1.;
const MAX_DEFENSE_DELAY: f32 = 12.;
pub const COUNTER_LOOKAHEAD_FRAMES: f32 = COUNTER_LAST + MAX_DEFENSE_DELAY;

pub fn counter_window(delay: f32) -> Option<std::ops::RangeInclusive<f32>> {
    (0.0..=MAX_DEFENSE_DELAY).contains(&delay)
        .then_some(delay + COUNTER_STARTUP..=delay + COUNTER_LAST)
}

#[derive(Default)]
pub struct CounterHistory(Vec<(CounterMove, Vec<Hitbox>)>);

impl CounterHistory {
    const CAPACITY: usize = 64;

    pub const fn new() -> Self {
        Self(Vec::new())
    }

    // Store first-active-frame capsules relative to the attacker, not the stage.
    fn remember(&mut self, attack: &CounterSample) {
        let [root_x, root_y] = attack.root.position;
        let relative = |[x, y, z]: [f32; 3]| [x - root_x, y - root_y, z - attack.depth];
        let hits = attack
            .hits
            .iter()
            .map(|hit| Hitbox {
                start: relative(hit.start),
                end: relative(hit.end),
                radius: hit.radius,
                velocity: [0.; 2],
            })
            .collect();
        self.0.retain(|(key, _)| *key != attack.key);
        if self.0.len() == Self::CAPACITY {
            self.0.remove(0);
        }
        self.0.push((attack.key, hits));
    }

    pub fn observe(&mut self, frame: &CounterFrame) -> Option<(u32, f32)> {
        let mut earliest = None;
        for attack in &frame.attacks {
            let time = attack.first - attack.frame;
            if !attack.hits.is_empty() {
                if time == 0. {
                    self.remember(attack);
                }
                continue;
            }
            if time == 0. || !(0.0..=COUNTER_LOOKAHEAD_FRAMES).contains(&time) {
                continue;
            }
            let Some((defender, body)) = frame.defender else {
                continue;
            };
            let Some((_, hits)) = self.0.iter().find(|(key, _)| *key == attack.key) else {
                continue;
            };
            let Some([x, y]) = attack.root.offset_to(defender, time) else {
                continue;
            };
            let origin = [
                x + body.origin[0] - defender.position[0],
                y + body.origin[1] - defender.position[1],
                body.origin[2] - attack.depth,
            ];
            // Test contact at activation, never sweep a future hit through startup.
            let contacts = hits.iter().any(|hit| {
                body_contact(*hit, origin, [0.; 2], body.dimensions, 0., [None; 2]).is_some()
            });
            if contacts {
                earliest = crate::shared::timing::earlier_contact(earliest, attack.key.source, time);
            }
        }
        earliest
    }
}

/// How many frames to look ahead to shield against incoming attacks.
pub const LOOKAHEAD_FRAMES: f32 = 10.0;
/// How many frames to hold before letting go of the shield.
pub const HOLD_FRAMES: f32 = 4.0;
/// Geometry comes from native observations, not the scan settings.
#[derive(Clone, Copy)]
pub struct Envelope {
    pub forecast: f32,
}
impl Default for Envelope {
    fn default() -> Self {
        Self::BASE
    }
}
impl Envelope {
    pub const BASE: Self = Self {
        forecast: LOOKAHEAD_FRAMES,
    };

    pub fn with_delivery_delay(self, delay: f32) -> Self {
        if self.forecast > 0. && (0.0..=MAX_DEFENSE_DELAY).contains(&delay) {
            Self {
                forecast: self.forecast + delay,
            }
        } else {
            self
        }
    }
}

/// Predict whether an opponent's attack will become active within the forecast window.
pub fn referenced_imminent_attack_with(
    kind: i32,
    motion: u64,
    frame: f32,
    rate: f32,
    forecast: f32,
) -> bool {
    if !frame.is_finite()
        || frame < 0.0
        || !rate.is_finite()
        || rate <= 0.0
        || !forecast.is_finite()
        || forecast < 0.0
    {
        return false;
    }
    crate::fighters::fighter_data::fighter(kind)
        .and_then(|p| p.move_for_motion(motion))
        .is_some_and(|m| {
            m.has_damage_data() && {
                m.active.iter().any(|w| {
                    frame < f32::from(w.last) + 1.
                        && ((f32::from(w.first) - frame) / rate).max(0.) <= forecast
                })
            }
        })
}

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct GuardClock {
    /// Native fighter status observed for the guard decision.
    pub status: i32,
    /// Native motion hash observed for the guard decision.
    pub motion: u64,
    /// Current native animation frame.
    pub frame: f32,
    /// Native animation playback rate.
    pub rate: f32,
    /// Whether native animation progress is stopped, such as hitstop.
    pub stopped: bool,
}
#[derive(Default)]
pub struct GuardHold {
    /// Previous guard-clock sample used to measure native progress.
    previous: Option<GuardClock>,
    /// Previous opponent clock used for live ledge-defense timing.
    previous_enemy: Option<(u32, GuardClock)>,
    /// Remaining native-frame shield tail after a threat ends.
    remaining: f32,
    stalled_updates: u8,
    ready: bool,
}
pub type Runtime = super::OptionalRuntime<GuardHold>;

pub struct GuardSample<'a> {
    pub eligible: bool,
    pub ready: bool,
    pub threat: bool,
    pub context: &'a gameplay::GameplayContext,
    pub stopped: bool,
    pub manual_shield: bool,
    pub hold: f32,
    pub enemy: Option<(u32, GuardClock)>,
}

impl Runtime {
    pub fn guarding(&self) -> bool {
        self.output().owned != 0
    }

    /// Return immediate threat priority separately from the lingering shield input.
    pub fn sample_guard(&mut self, input: GuardSample<'_>) -> bool {
        use crate::fighters::native_states::{GUARD, GUARD_DAMAGE, GUARD_ON};
        use crate::shared::native_input::{
            ASSIST_BUTTONS, MAPPER_LEFT_STICK_DIRECTIONS, MAPPER_RIGHT_STICK_DIRECTIONS, MAPPER_ZR,
        };
        let GuardSample {
            eligible,
            ready,
            threat,
            context,
            stopped,
            manual_shield,
            hold,
            enemy,
        } = input;
        let status =
            super::out_of_shield::shield_action_status(context.status, context.shield_stun_frames);
        let hand_back = !threat && !stopped && status != GUARD_DAMAGE && manual_shield;
        let eligible = eligible && !hand_back;
        let ready = eligible && ready;
        let clock = GuardClock {
            status,
            motion: context.motion_kind,
            frame: context.motion_frame,
            rate: context.motion_rate,
            stopped,
        };
        let enemy = enemy.filter(|_| ready && matches!(status, GUARD_ON | GUARD));
        self.evaluate(|guard| {
            if !guard.sample_when_ready(eligible, ready, threat, clock, hold, enemy) {
                return gameplay::ControllerOutput::NONE;
            }
            gameplay::ControllerOutput {
                consume_trigger: true,
                requested: MAPPER_ZR,
                owned: ASSIST_BUTTONS
                    | MAPPER_LEFT_STICK_DIRECTIONS
                    | MAPPER_RIGHT_STICK_DIRECTIONS,
                stick: Some([0., 0.]),
                native_short_hop: false,
            }
        });
        ready && threat
    }
}

impl GuardHold {
    pub const fn clock_source(&self) -> Option<u32> {
        match self.previous_enemy {
            Some((id, _)) => Some(id),
            None => None,
        }
    }

    pub const fn new() -> Self {
        Self {
            previous: None,
            previous_enemy: None,
            remaining: 0.,
            stalled_updates: 0,
            ready: false,
        }
    }

    /// Called once per accepted fighter snapshot, never per controller poll.
    /// A frozen pair of poses cannot be used as an indefinite shield timer.
    pub fn begin_update(&mut self) {
        if self.remaining > 0. {
            self.stalled_updates = self.stalled_updates.saturating_add(1);
        }
    }

    /// Samples the default four-frame shield tail after an approaching threat.
    pub fn sample(&mut self, eligible: bool, threat: bool, c: GuardClock) -> bool {
        self.sample_with_duration(eligible, threat, c, HOLD_FRAMES)
    }
    /// Samples a caller-supplied shield-tail duration in native frames.
    pub fn sample_with_duration(
        &mut self,
        eligible: bool,
        threat: bool,
        c: GuardClock,
        hold: f32,
    ) -> bool {
        self.sample_inner(eligible, threat, c, hold, None, false)
    }
    /// Samples a shield tail using a progressing copied opponent clock.
    pub fn sample_with_progress(
        &mut self,
        eligible: bool,
        threat: bool,
        c: GuardClock,
        hold: f32,
        enemy: Option<(u32, GuardClock)>,
    ) -> bool {
        self.sample_inner(eligible, threat, c, hold, enemy, true)
    }
    /// Remember observed threats during temporary native guard lockout, but
    /// emit shield input only once guarding is available.
    pub fn sample_when_ready(
        &mut self,
        eligible: bool,
        ready: bool,
        threat: bool,
        c: GuardClock,
        hold: f32,
        enemy: Option<(u32, GuardClock)>,
    ) -> bool {
        if ready && !self.ready {
            // Readiness often returns on a status/motion transition. Do not
            // treat that transition as expiry of an undelivered shield tail.
            self.previous = None;
            self.previous_enemy = None;
        }
        let guarding = self.sample_with_progress(eligible, threat, c, hold, enemy);
        self.ready = eligible && ready;
        guarding && ready
    }

    /// Performs the shared guard-tail state update.
    fn sample_inner(
        &mut self,
        eligible: bool,
        threat: bool,
        c: GuardClock,
        hold: f32,
        enemy: Option<(u32, GuardClock)>,
        source_aware: bool,
    ) -> bool {
        if !eligible || !hold.is_finite() || !(0.0..=20.0).contains(&hold) {
            *self = Self::default();
            return false;
        }
        // A gap between multihit hitboxes must not release an existing shield
        // during native shieldstun. Never generate an attack on shield release.
        let threat = threat || c.status == crate::fighters::native_states::GUARD_DAMAGE;
        if threat || c.stopped {
            self.stalled_updates = 0;
        }
        let stationary_guard = source_aware
            && c.rate == 0.
            && crate::assistance::out_of_shield::ground_grab_state(c.status);
        // Normalize only the copied clock; the opponent supplies elapsed time
        // while the native guard pose has zero playback rate.
        let c = if stationary_guard {
            GuardClock { rate: 1., ..c }
        } else {
            c
        };
        let valid = c.motion != crate::shared::timing::NO_MOTION_KIND
            && c.frame.is_finite()
            && c.frame >= 0.0
            && c.rate.is_finite()
            && c.rate > 0.0;
        if !valid {
            // Hitstop may freeze/reset the guard pose. Preserve its tail until
            // an advancing clock returns; unknown non-stopped clocks fail open.
            if c.stopped {
                if threat {
                    self.remaining = hold;
                }
                self.previous = None;
                self.previous_enemy = None;
                return threat || self.remaining > 0.;
            }
            *self = Self::default();
            return threat;
        }
        let mut elapsed = if c.stopped || stationary_guard {
            0.0
        } else {
            self.previous.map_or(0.0, |p| {
                crate::shared::timing::motion_progress(
                    Some(crate::shared::timing::MotionStamp::new(
                        p.status, p.motion, p.frame, p.rate,
                    )),
                    crate::shared::timing::MotionStamp::new(c.status, c.motion, c.frame, c.rate),
                )
                .elapsed(0.0, 1.0)
                .unwrap_or(hold)
            })
        };
        let enemy = enemy.filter(|(_, e)| {
            e.motion != crate::shared::timing::NO_MOTION_KIND
                && e.frame.is_finite()
                && e.frame >= 0.
                && e.rate.is_finite()
                && e.rate > 0.
                && !e.stopped
                && !matches!(
                    e.status,
                    crate::fighters::native_states::GUARD_ON
                        | crate::fighters::native_states::GUARD
                        | crate::fighters::native_states::status::CLIFF_WAIT
                        | crate::fighters::native_states::status::OTTOTTO
                        | crate::fighters::native_states::status::OTTOTTO_WAIT
                )
        });
        let enemy_elapsed = enemy.and_then(|(id, e)| {
            let previous = self
                .previous_enemy
                .filter(|(old, _)| *old == id)
                .map(|(_, p)| {
                    crate::shared::timing::MotionStamp::new(p.status, p.motion, p.frame, p.rate)
                });
            crate::shared::timing::motion_progress(
                previous,
                crate::shared::timing::MotionStamp::new(e.status, e.motion, e.frame, e.rate),
            )
            .elapsed(0., 1.)
            .filter(|n| n.is_finite() && (0.0..=8.0).contains(n))
        });
        // The reader omits stopped opponents. Retain the last advancing stamp
        // only for this tail; elapsed time still requires the same source ID.
        if c.stopped {
            self.previous_enemy = None;
        } else if threat || enemy.is_some() {
            self.previous_enemy = enemy;
        }
        if source_aware
            && !c.stopped
            && elapsed == 0.
            && crate::assistance::out_of_shield::ground_grab_state(c.status)
        {
            if let Some(delta) = enemy_elapsed {
                elapsed = delta;
            } else if !threat && self.stalled_updates == 0 {
                // A caller without an update clock cannot bound a frozen hold.
                // Live snapshots use the stalled-update deadline below when
                // the last projectile disappears or its fighter clock is lost.
                self.remaining = 0.;
            }
        }
        self.previous = Some(c);
        if elapsed > 0. {
            self.stalled_updates = 0;
        } else if !threat && !c.stopped && f32::from(self.stalled_updates) >= self.remaining.max(1.)
        {
            self.remaining = 0.;
        }
        self.remaining = if threat {
            hold
        } else {
            (self.remaining - elapsed).max(0.0)
        };
        if !threat && self.remaining == 0. {
            self.previous_enemy = None;
        }
        threat || self.remaining > 0.0
    }
}

#[cfg(test)]
#[path = "../../tests/unit/policy_autopilot_guard.rs"]
mod tests;
