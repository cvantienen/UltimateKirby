//! Small geometric warning envelope, not native hitbox/hurtbox collision data.
//! Only use this for a fighter with an active or verified imminent attack.

use crate::shared::observations::trajectory::Motion;

/// Incoming evidence is not proof of native collision. Observed hitboxes still
/// use an estimated defender body; warnings never supply contact timing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum IncomingAssessment {
    Clear,
    ObservedGeometry { source: Option<u32>, time: Option<f32>, hit: bool },
    CatalogEstimate { source: Option<u32>, time: Option<f32> },
    WarningOnly { source: Option<u32>, requires_guard: bool },
}

impl IncomingAssessment {
    /// Measured contacts outrank warnings; among contacts retain the earliest.
    pub fn merge(self, candidate: Self) -> Self {
        let rank = |value: Self| match value {
            Self::ObservedGeometry { time: Some(time), hit: true, .. }
                if time.is_finite() && time >= 0. => (4, -time),
            Self::CatalogEstimate { time: Some(time), .. }
                if time.is_finite() && time >= 0. => (3, -time),
            value if value.requires_guard() => (2, 0.),
            Self::ObservedGeometry { .. } => (1, 0.),
            _ => (0, 0.),
        };
        if rank(candidate) > rank(self) { candidate } else { self }
    }

    /// A catalog window only places two fighter roots near each other.
    /// Require a measured hitbox sweep before pressing or renewing shield.
    pub fn imminent(self, delay: f32) -> bool {
        (0.0..=12.).contains(&delay)
            && matches!(self, Self::ObservedGeometry { hit: true, time: Some(t), .. }
                if (0.0..=delay + 3.).contains(&t))
    }

    pub const fn requires_guard(self) -> bool {
        match self {
            Self::Clear => false,
            Self::ObservedGeometry { hit, .. } => hit,
            Self::CatalogEstimate { .. } => true,
            Self::WarningOnly { requires_guard, .. } => requires_guard,
        }
    }

    pub const fn source(self) -> Option<u32> {
        match self {
            Self::Clear => None,
            Self::ObservedGeometry { source, .. }
            | Self::CatalogEstimate { source, .. }
            | Self::WarningOnly { source, .. } => source,
        }
    }

    pub fn contact(self) -> Option<crate::shared::observations::gameplay::ContactEstimate> {
        use crate::shared::observations::gameplay::{ContactConfidence, ContactEstimate};
        match self {
            Self::ObservedGeometry { time: Some(time), hit: true, .. } =>
                ContactEstimate::new(time, ContactConfidence::ObservedGeometry),
            Self::CatalogEstimate { time: Some(time), .. } =>
                ContactEstimate::new(time, ContactConfidence::Estimated),
            _ => None,
        }
    }
}

/// World-space hitbox geometry shared by attack and projectile threat checks.
#[derive(Clone, Copy, Debug)]
pub struct Hitbox {
    /// First endpoint of the world-space hitbox segment.
    pub start: [f32; 3],
    /// Second endpoint of the world-space hitbox segment.
    pub end: [f32; 3],
    /// Hitbox radius in world units.
    pub radius: f32,
    /// Source world velocity in units/game frame; the sweep subtracts defender velocity.
    pub velocity: [f32; 2],
}
/// How many frames to look ahead to shield against incoming attacks.
pub const LOOKAHEAD_FRAMES: f32 = 10.0;
/// How many frames to hold before letting go of the shield.
pub const HOLD_FRAMES: f32 = 4.0;
/// Represents the warning envelope for detecting approaching attacks.
/// This envelope defines the scanning and warning regions along the x and y axes, as well as the dimensions and forecast time for detecting incoming attacks.
/// containss:
/// - `recovery_depth`: Downward warning depth for known recovery startups.
/// - `warning_x` and `warning_y`: The warning region along the x and y axes.
/// - `half_width`, `height`, and `half_depth`: The dimensions of the envelope.
/// - `forecast`: The forecast time for detecting incoming attacks.
#[derive(Clone, Copy)]
pub struct Envelope {
    pub recovery_depth: f32,
    pub warning_x: f32,
    pub warning_y: f32,
    pub half_width: f32,
    pub height: f32,
    pub half_depth: f32,
    pub forecast: f32,
}
impl Envelope {
    /// Scale only the estimated body; scan distances and forecast stay in world units.
    pub fn scaled_body(mut self, scale: f32) -> Option<Self> {
        if !scale.is_finite() || !(0.01..=10.).contains(&scale) {
            return None;
        }
        self.half_width *= scale;
        self.height *= scale;
        self.half_depth *= scale;
        [self.half_width, self.height, self.half_depth]
            .into_iter()
            .all(|value| value.is_finite() && value > 0.)
            .then_some(self)
    }
}

impl Default for Envelope {
    fn default() -> Self {
        Self::BASE
    }
}

impl Envelope {
    pub const BASE: Self = Self {
        recovery_depth: 96.,
        warning_x: 24.,
        warning_y: 28.,
        half_width: 6.,
        height: 18.,
        half_depth: 6.,
        forecast: LOOKAHEAD_FRAMES,
    };
}

/// Root positions/velocities are in world units and game frames. Five-frame
/// linear projection helps with approaching aerials, but cannot predict startup,
/// acceleration, teleports, projectiles or the actual shape of an attack.
pub fn approaching_active_attack(
    own: [f32; 2],
    own_velocity: [f32; 2],
    enemy: [f32; 2],
    enemy_velocity: [f32; 2],
) -> bool {
    approaching_active_attack_with(
        own,
        own_velocity,
        enemy,
        enemy_velocity,
        Envelope::default(),
    )
}
/// Checks whether approaching active attack with the given envelope.
pub fn approaching_active_attack_with(
    own: [f32; 2],
    own_velocity: [f32; 2],
    enemy: [f32; 2],
    enemy_velocity: [f32; 2],
    e: Envelope,
) -> bool {
    nearby_contact(
        Motion { position: own, velocity: own_velocity, air: None },
        Motion { position: enemy, velocity: enemy_velocity, air: None }, e,
    ).is_some()
}

pub fn nearby_contact(own: Motion, enemy: Motion, e: Envelope) -> Option<f32> {
    own.entry(enemy, warning_bounds(e), 0., e.forecast)
}

fn warning_bounds(e: Envelope) -> [[f32; 2]; 2] {
    [[-e.warning_x, e.warning_x], [-e.warning_y, e.warning_y]]
}

/// Root-space startup evidence must overlap proximity and an active window at
/// the same time; proximity during startup alone is not incoming contact.
pub fn referenced_attack_approaches(
    own: [f32; 2],
    own_velocity: [f32; 2],
    enemy: [f32; 2],
    enemy_velocity: [f32; 2],
    kind: i32,
    motion: u64,
    frame: f32,
    rate: f32,
    e: Envelope,
) -> bool {
    startup_contact(
        Motion { position: own, velocity: own_velocity, air: None },
        Motion { position: enemy, velocity: enemy_velocity, air: None },
        kind, motion, frame, rate, e,
    ).is_some()
}

/// Earliest overlap with a catalog active window. This is only a root estimate.
pub fn startup_contact(
    own: Motion, enemy: Motion, kind: i32, motion: u64,
    frame: f32, rate: f32, e: Envelope,
) -> Option<f32> {
    if !frame.is_finite() || frame < 0. || !rate.is_finite() || rate <= 0.
        || !e.forecast.is_finite() { return None; }
    let attack = crate::fighters::fighter_data::fighter(kind)?
        .move_for_motion(motion)?;
    if !attack.has_damage_data() { return None; }
    attack.active.iter().filter_map(|active| {
        let start = ((f32::from(active.first) - frame) / rate).max(0.);
        let end = (f32::from(active.last) + 1. - frame) / rate;
        own.entry(enemy, warning_bounds(e), start, end.min(e.forecast))
            .filter(|time| *time < end)
    }).min_by(f32::total_cmp)
}

/// A nearby Up-B can reach the stage before its first active-hitbox observation.
/// Reserve shield conservatively during its native startup/first continuation;
/// active geometry handles later phases. This does not confirm a hit or punish.
pub fn recovery_warning(
    kind: i32,
    status: i32,
    previous: i32,
    own: [f32; 2],
    velocity: [f32; 2],
    enemy: [f32; 2],
    enemy_velocity: [f32; 2],
    envelope: Envelope,
) -> bool {
    // Recovery startup can have zero speed before a sudden upward burst. Use
    // the existing scan depth below the stage, rather than extrapolating zero
    // velocity and waiting until the rising hitbox is already beside us.
    let mut warning = envelope;
    if enemy[1] < own[1] - warning.warning_y && enemy_velocity[1] >= velocity[1] {
        warning.warning_y = warning.warning_y.max(warning.recovery_depth);
    }
    crate::policies::reaction_rules::automatic_up_b_status(kind, status, previous)
        && approaching_active_attack_with(own, velocity, enemy, enemy_velocity, warning)
}

/// Predict only move families described by the actual opponent's compiled
/// profile. Unknown attacks retain active-hitbox fallback, never Kirby data.
/// Verified compiled active windows, including aerials, jabs and other mapped
/// attacks. Unknown/ambiguous motion mappings do not invent startup timing.
pub fn referenced_imminent_attack(kind: i32, motion: u64, frame: f32, rate: f32) -> bool {
    referenced_imminent_attack_with(kind, motion, frame, rate, LOOKAHEAD_FRAMES)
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
                    frame <= w.last as f32 && ((w.first as f32 - frame) / rate).max(0.0) <= forecast
                })
            }
        })
}
/// Swept hitbox capsule versus a conservative standing defensive envelope.
/// Body bounds are estimates, not live hurtboxes; reads never alter attack geometry.
pub fn active_hitbox_threat(position: [f32; 3], velocity: [f32; 2], h: Hitbox) -> bool {
    active_hitbox_threat_with(position, velocity, h, Envelope::default())
}
/// Swept hitbox capsule versus a caller-supplied estimated body envelope.
pub fn active_hitbox_threat_with(
    position: [f32; 3],
    velocity: [f32; 2],
    h: Hitbox,
    e: Envelope,
) -> bool {
    active_hitbox_contact(position, velocity, h, e).is_some()
}

pub fn active_hitbox_contact(
    position: [f32; 3],
    velocity: [f32; 2],
    h: Hitbox,
    e: Envelope,
) -> Option<crate::shared::observations::gameplay::ContactEstimate> {
    active_hitbox_contact_with_air(position, velocity, h, e, [None; 2])
}

pub fn active_hitbox_contact_with_air(
    position: [f32; 3],
    velocity: [f32; 2],
    h: Hitbox,
    e: Envelope,
    air: [Option<crate::shared::observations::gameplay::AirPhysics>; 2],
) -> Option<crate::shared::observations::gameplay::ContactEstimate> {
    if !position
        .iter()
        .chain(velocity.iter())
        .chain(h.start.iter())
        .chain(h.end.iter())
        .chain(h.velocity.iter())
        .chain([&h.radius])
        .all(|x| x.is_finite())
        || !(0.0..=100.0).contains(&h.radius)
        || h.radius == 0.0
    {
        return None;
    }
    if ![e.half_width, e.height, e.half_depth]
        .iter()
        .all(|v| v.is_finite() && *v > 0.)
    {
        return None;
    }
    crate::shared::observations::projectile_geometry::swept_capsule_with_air(
        h,
        [
            position[0] - e.half_width,
            position[1],
            position[2] - e.half_depth,
        ],
        [
            position[0] + e.half_width,
            position[1] + e.height,
            position[2] + e.half_depth,
        ],
        velocity,
        e.forecast,
        air,
    ).and_then(|time| crate::shared::observations::gameplay::ContactEstimate::new(
        time, crate::shared::observations::gameplay::ContactConfidence::ObservedGeometry,
    ))
}

/// Runtime Smash data carried by `GuardClock`.
#[derive(Clone, Copy)]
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
/// Runtime Smash data carried by `GuardHold`.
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
            && crate::policies::out_of_shield::ground_grab_state(c.status);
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
                .map(|(_, p)| crate::shared::timing::MotionStamp::new(p.status, p.motion, p.frame, p.rate));
            crate::shared::timing::motion_progress(
                previous,
                crate::shared::timing::MotionStamp::new(e.status, e.motion, e.frame, e.rate),
            )
            .elapsed(0., 1.)
            .filter(|n| n.is_finite() && (0.0..=8.0).contains(n))
        });
        self.previous_enemy = if c.stopped { None } else { enemy };
        if source_aware
            && !c.stopped
            && elapsed == 0.
            && crate::policies::out_of_shield::ground_grab_state(c.status)
        {
            if let Some(delta) = enemy_elapsed {
                elapsed = delta;
            } else if !threat {
                self.remaining = 0.;
            }
        }
        self.previous = Some(c);
        if elapsed > 0. {
            self.stalled_updates = 0;
        } else if !threat && !c.stopped && f32::from(self.stalled_updates) >= hold.max(1.) {
            self.remaining = 0.;
        }
        self.remaining = if threat {
            hold
        } else {
            (self.remaining - elapsed).max(0.0)
        };
        threat || self.remaining > 0.0
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/policy_autopilot_guard.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../tests/unit/policy_autopilot_guard_approach.rs"]
mod approach_regressions;
