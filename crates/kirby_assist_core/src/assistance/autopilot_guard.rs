//! Live hitbox sweeps and guard input timing.

use crate::shared::observations::gameplay;

/// Contact predictions are estimates. Proximity warnings alone never start guard.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum IncomingAssessment {
    Clear,
    /// At least one relevant source or target could not be measured.
    Unavailable,
    ObservedGeometry {
        source: Option<u32>,
        time: Option<f32>,
        hit: bool,
    },
}

impl IncomingAssessment {
    /// Prefer measured contacts, then earliest arrival and lowest known source ID.
    pub fn merge(self, candidate: Self) -> Self {
        let rank = |value: Self| match value {
            Self::ObservedGeometry { source, time: Some(time), hit: true }
                if time.is_finite() && time >= 0. => (4, -time, source.map(std::cmp::Reverse)),
            Self::Unavailable => (3, 0., None),
            Self::ObservedGeometry { .. } => (1, 0., None),
            Self::Clear => (0, 0., None),
        };
        if rank(candidate) > rank(self) {
            candidate
        } else {
            self
        }
    }

    /// Only measured contacts can trigger a timed response.
    pub fn contact_within(self, delay: f32, lead: f32) -> bool {
        (0.0..=MAX_DEFENSE_DELAY).contains(&delay)
            && (0.0..=120.).contains(&lead)
            && matches!(self, Self::ObservedGeometry { hit: true, time: Some(t), .. }
                if (0.0..=delay + lead).contains(&t))
    }

    pub fn requires_guard(self) -> bool {
        self.contact().is_some()
    }

    pub const fn source(self) -> Option<u32> {
        match self {
            Self::ObservedGeometry { source, .. } => source,
            Self::Clear | Self::Unavailable => None,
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
    projectile_geometry::BodyBounds,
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

impl CounterMove {
    fn move_data(self) -> Option<&'static crate::fighters::fighter_data::MoveData> {
        crate::fighters::fighter_data::observed_attack(self.kind, self.status, self.motion)
    }

    /// Avoid expensive body reads for recovery, unrelated motions and starts
    /// beyond every enabled defensive window.
    pub fn startup(self, frame: f32, rate: f32, counter: bool) -> Option<([f32; 2], &'static str)> {
        if !crate::shared::timing::clock_known(self.motion, frame, rate)
            || self.facing.abs() != 1. || !(0.01..=10.).contains(&self.scale)
        { return None; }
        use crate::fighters::{fighter_data, native_states::status};
        if matches!(self.status, status::ATTACK_S4_HOLD | status::ATTACK_LW4_HOLD | status::ATTACK_HI4_HOLD) {
            return None;
        }
        let data = match self.move_data() {
            Some(data) => data,
            None if counter => fighter_data::counter_special(self.kind, self.status, self.motion)?,
            None => return None,
        };
        if !data.has_damage_data() { return None; }
        // During a multi-hit gap only the next future swing can threaten us.
        let span = data.active.iter().map(|s| s.native_frames())
            .filter(|span| span.start > frame)
            .min_by(|a, b| a.start.total_cmp(&b.start))?;
        let start = (span.start - frame) / rate;
        let stop = ((span.end - frame) / rate).next_down().min(120.);
        (start > 0. && start <= stop).then_some(([start, stop], &data.name))
    }
}

pub struct CounterSample {
    pub key: CounterMove,
    pub rate: f32,
    pub frame: f32,
    pub root: Motion,
    pub depth: f32,
    /// Attacker bounds for a known but not yet active strike.
    pub body: Option<BodyBounds>,
    /// Each capsule retains its native shieldability, including mixed attacks.
    pub hits: Vec<(Hitbox, bool)>,
}

impl CounterSample {
    fn close_startup(&self, defender: Motion, body: BodyBounds, counter: bool, learned: &[LearnedStart]) -> Option<f32> {
        let (window, name) = self.key.startup(self.frame, self.rate, counter)?;
        // The first observed hitbox can fall between chart frames. Prefer its
        // measured geometry only for the swing that contains that sample.
        if learned.iter().any(|s| {
            s.matches_move(self)
                && (window[0]..=window[1]).contains(&((s.frame - self.frame) / self.rate))
        }) {
            return None;
        }
        if self.key.scale == 1. && self.key.situation == crate::fighters::native_states::situation::GROUND {
            let mut spheres = crate::fighters::fighter_data::ground_spheres(self.key.kind, name, self.key.facing).peekable();
            if spheres.peek().is_some() {
                return spheres.filter_map(|(frame, center, radius)| {
                    let time = (f32::from(frame) - 1. - self.frame) / self.rate;
                    if !(window[0]..=window[1]).contains(&time) { return None; }
                    let hit = Hitbox { start: center, end: center, radius, velocity: [0.; 2] };
                    self.root.strike_contact(self.depth, defender, body, hit, time, 1. / self.rate)
                }).min_by(f32::total_cmp);
            }
        }
        let own = self.body?;
        let direction = match name {
            "Back Air" => -self.key.facing,
            "Neutral Air" | "Down Smash" | "Up Air" | "Down Air" => 0.,
            "Up Smash" | "Up Tilt" if counter => 0.,
            _ => self.key.facing,
        };
        self.root.startup_contact((own, self.depth), (defender, body), direction, None, window)
    }
}

#[derive(Default)]
pub struct CounterFrame {
    pub defender: Option<(Motion, BodyBounds)>,
    pub attacks: Vec<CounterSample>,
}

const MAX_DEFENSE_DELAY: f32 = 12.;

/// React immediately to projected contacts within the short defense forecast
/// after activation. A late first sighting still warrants an attempt. This is
/// a prediction horizon, not a claim about the duration of a native counter.
pub fn counter_window(kind: i32, delay: f32) -> Option<std::ops::RangeInclusive<f32>> {
    if !(0.0..=MAX_DEFENSE_DELAY).contains(&delay) { return None; }
    let start = f32::from(crate::fighters::fighter_data::fighter(kind)?.counter_startup?) + delay;
    Some(0.0..=start + LOOKAHEAD_FRAMES)
}

struct LearnedStart {
    key: CounterMove,
    frame: f32,
    rate: f32,
    hits: Vec<(Hitbox, bool)>,
}

impl LearnedStart {
    fn matches_move(&self, attack: &CounterSample) -> bool {
        self.key == attack.key && self.rate == attack.rate
    }

    fn matches_start(&self, attack: &CounterSample) -> bool {
        self.matches_move(attack) && (self.frame - attack.frame).abs() < 0.001
    }
}

#[derive(Default)]
pub struct CounterHistory {
    starts: Vec<LearnedStart>,
    inactive: Vec<(CounterMove, f32, f32)>,
    guarded: Option<(CounterMove, f32)>,
}

impl CounterHistory {
    const CAPACITY: usize = 64;

    pub const fn new() -> Self {
        Self { starts: Vec::new(), inactive: Vec::new(), guarded: None }
    }

    /// Only extend an existing block through a gap in that same attack.
    /// A rewind, changed move, or final active frame ends the reservation.
    pub fn guard_followup(
        &mut self, frame: Option<&CounterFrame>, incoming: IncomingAssessment,
        shielding: bool, stopped: bool, horizon: f32,
    ) -> Option<u32> {
        let previous = self.guarded.take();
        if !shielding && !incoming.contact_within(0., horizon) { return None; }
        if stopped {
            self.guarded = previous;
            return None;
        }
        let source = if incoming.contact_within(0., horizon) {
            incoming.source()?
        } else {
            previous?.0.source
        };
        let attack = frame?.attacks.iter().find(|a| a.key.source == source)?;
        let key = attack.key;
        if !crate::shared::timing::clock_known(key.motion, attack.frame, attack.rate) { return None; }
        let data = key.move_data()?;
        if data.active.len() < 2 || !data.has_damage_data() { return None; }
        let continuing = previous.is_some_and(|(old, last)| old == key && attack.frame >= last);
        if !continuing && !incoming.contact_within(0., horizon) { return None; }
        let next = data.active.iter().map(|span| span.native_frames())
            .filter(|span| span.start > attack.frame).min_by(|a, b| a.start.total_cmp(&b.start))?;
        self.guarded = Some((key, attack.frame));
        // observe() already projected a learned swing, including shieldability.
        // Only bridge by timing alone while the next swing is still unknown.
        (shielding && continuing && next.start - attack.frame <= horizon * attack.rate
            && !self.starts.iter().any(|s| s.matches_move(attack) && next.contains(&s.frame)))
            .then_some(source)
    }

    // Store first-active-frame capsules relative to the attacker, not the stage.
    fn remember(&mut self, attack: &CounterSample) {
        let [root_x, root_y] = attack.root.position;
        let relative = |[x, y, z]: [f32; 3]| [x - root_x, y - root_y, z - attack.depth];
        let hits = attack
            .hits
            .iter()
            .map(|(hit, shieldable)| (Hitbox {
                start: relative(hit.start),
                end: relative(hit.end),
                radius: hit.radius,
                velocity: [0.; 2],
            }, *shieldable))
            .collect();
        self.starts.retain(|start| !start.matches_start(attack));
        if self.starts.len() == Self::CAPACITY {
            self.starts.remove(0);
        }
        self.starts.push(LearnedStart { key: attack.key, frame: attack.frame, rate: attack.rate, hits });
    }

    pub fn observe(&mut self, frame: &CounterFrame, counter: bool) -> Option<(u32, f32)> {
        let mut earliest = None;
        for attack in &frame.attacks {
            let key = attack.key;
            if !crate::shared::timing::clock_known(key.motion, attack.frame, attack.rate) { continue; }
            if attack.hits.is_empty() {
                // Acquisition omits unreadable slots and stopped fighters. An observed
                // inactive pose at the learned start disproves just that swing.
                self.starts.retain(|start| !start.matches_start(attack));
            } else {
                // Specials and later swings often have no catalog motion. Require
                // an observed inactive-to-active transition on consecutive frames.
                let onset = self.inactive.iter().any(|&(previous, last, rate)| {
                    previous == key && rate == attack.rate && (attack.frame - last - rate).abs() < 0.001
                });
                let catalog = || key.move_data()
                    .is_some_and(|m| m.has_damage_data() && m.active.iter()
                        .any(|span| span.native_frames().start == attack.frame));
                if onset || catalog() || self.starts.iter().any(|start| start.matches_start(attack)) {
                    self.remember(attack);
                }
            }
            // Project only strictly later starts, even during another active swing.
            let Some((defender, body)) = frame.defender else { continue };
            // First use is shared by guard, spacing, shield punishes and counter.
            // Once learned, an actual miss or unblockable shape wins over proximity.
            if attack.hits.is_empty() && attack.body.is_some() {
                if let Some(time) = attack.close_startup(defender, body, counter, &self.starts) {
                    earliest = crate::shared::timing::earlier_contact(earliest, key.source, time);
                }
            }
            for start in &self.starts {
                if !start.matches_move(attack) { continue; }
                let time = (start.frame - attack.frame) / start.rate;
                if !(time > 0. && time <= 120.) { continue; }
                // A fast approach may enter the copied volume between two polls.
                // Never carry the first shape into a different animation frame.
                let duration = ((1. - start.frame.fract()) / start.rate).min(120. - time);
                for &(hit, shieldable) in &start.hits {
                    if !counter && !shieldable { continue; }
                    if let Some(eta) = attack.root.strike_contact(
                        attack.depth, defender, body, hit, time, duration,
                    ) {
                        earliest = crate::shared::timing::earlier_contact(earliest, key.source, eta);
                    }
                }
            }
        }
        self.inactive.clear();
        self.inactive.extend(frame.attacks.iter().filter(|a| a.hits.is_empty())
            .map(|a| (a.key, a.frame, a.rate)));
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

    /// Acquisition already includes delivery in the scan horizon. Use that
    /// same deadline for admission, including overlap-only mode at zero.
    pub fn includes(self, incoming: IncomingAssessment) -> bool {
        incoming.contact_within(0., self.forecast)
    }

    /// Live sweeps and learned startup predictions share one delivery window.
    pub fn contact_window(self, situation: i32, delay: f32) -> Self {
        let mut window = self.with_delivery_delay(delay);
        if situation == crate::fighters::native_states::situation::AIR {
            window.forecast = window.forecast.min(delay + 1.);
        }
        window
    }

    pub fn with_delivery_delay(self, delay: f32) -> Self {
        if !(0.0..=MAX_DEFENSE_DELAY).contains(&delay) {
            return Self { forecast: -1. };
        }
        if self.forecast > 0. {
            Self {
                forecast: self.forecast + delay,
            }
        } else {
            self
        }
    }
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
    last_tick: Option<u32>,
    last_deadline_update: Option<std::time::Instant>,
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
            last_tick: None,
            last_deadline_update: None,
            stalled_updates: 0,
            ready: false,
        }
    }

    /// Only the stalled-pose deadline uses the global counter. Keep evaluating
    /// readiness, manual handback, hitstop and real motion on every report.
    pub fn begin_tick(&mut self, tick: Option<u32>, captured: std::time::Instant, stopped: bool) {
        // During clock warm-up cap the frozen-pose watchdog at 60 Hz. This
        // cannot advance a sequence or supply an animation frame.
        let advance = match tick {
            Some(_) => tick != self.last_tick,
            None => self.last_deadline_update.is_some_and(|last| {
                captured.saturating_duration_since(last) >= std::time::Duration::from_nanos(16_666_667)
            }),
        };
        if advance && !stopped {
            self.begin_update();
        }
        if advance || stopped || self.last_deadline_update.is_none() {
            self.last_deadline_update = Some(captured);
        }
        self.last_tick = tick;
    }

    /// Without a verified counter retain the bounded observation fallback.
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
        if threat {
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
            } else if !threat && self.stalled_updates == 0 && self.last_deadline_update.is_none() {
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
