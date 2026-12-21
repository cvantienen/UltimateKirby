//! Shared gameplay observations and controller-input requests.
//!
//! These values are copied between automation policies and the live adapter.
//! They contain no game pointers and do not write native fighter state.

/// Maximum number of animation forecast frames considered for timing calculations.
const MAX_ANIMATION_FORECAST_FRAMES: f32 = 120.0;

/// Read-only animation timing; remaining values are measured in game frames.
/// This struct captures the timing information for a single animation,
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotionTiming {
    /// Animation Hash40 identifier, not a status ID or frame count.
    pub kind: u64,
    /// Animation frame, which can be fractional.
    pub frame: f32,
    /// Converts animation progress into game-frame time.
    pub rate: f32,
    /// None means unknown; Some(0.0) means the animation already ended.
    pub remaining: Option<f32>,
}

/// Convert an animation-frame deadline into game-frame time.
/// Invalid or past deadlines remain unknown instead of being treated as ready.
pub fn frames_until(frame: f32, deadline: f32, rate: f32) -> Option<f32> {
    if !frame.is_finite()
        || frame < 0.0
        || !deadline.is_finite()
        || !rate.is_finite()
        || rate <= 0.0
    {
        return None;
    }
    let remaining = (deadline - frame) / rate;
    (deadline > 0.0 && (0.0..=MAX_ANIMATION_FORECAST_FRAMES).contains(&remaining))
        .then_some(remaining)
}

/// Evidence behind a contact estimate; neither variant proves native collision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContactConfidence {
    ObservedGeometry,
    Estimated,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContactEstimate {
    pub in_frames: f32,
    pub confidence: ContactConfidence,
}

impl ContactEstimate {
    pub fn new(in_frames: f32, confidence: ContactConfidence) -> Option<Self> {
        (in_frames.is_finite() && (0.0..=120.0).contains(&in_frames))
            .then_some(Self { in_frames, confidence })
    }

    /// Requires known protection and actionability deadlines for a recovery punish.
    /// Range/geometry confidence remains separate from this timing guarantee.
    pub fn within_known_opening(
        self,
        vulnerable_in: Option<f32>,
        actionable_in: Option<f32>,
    ) -> bool {
        known_opening(self.in_frames, vulnerable_in, actionable_in)
    }

    /// Unknown deadlines impose no guarantee; known deadlines must contain contact.
    pub fn within_vulnerability_window(
        self,
        vulnerable_in: Option<f32>,
        actionable_in: Option<f32>,
    ) -> bool {
        vulnerable_in.is_none_or(|first| first.is_finite() && first >= 0.0 && self.in_frames >= first)
            && actionable_in.is_none_or(|last| last.is_finite() && last >= 0.0 && self.in_frames < last)
    }
}

/// One observed target event; a rewind or identity change starts another event.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PunishEvent {
    pub target: u32,
    pub status: i32,
    pub motion: Option<(u64, f32)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PunishCancellation {
    ScopeEnded,
    TargetChanged,
    IncomingThreat,
}

/// Copied eligibility for one proposed contact, not proof of native collision.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PunishOpportunity {
    pub event: PunishEvent,
    pub ready: bool,
    pub vulnerable_in: Option<f32>,
    pub actionable_in: Option<f32>,
    pub delivery_allowance: f32,
    /// Includes delivery allowance exactly once.
    pub contact: ContactEstimate,
    pub cancellation: Option<PunishCancellation>,
}

impl PunishOpportunity {
    pub fn from_opponent(enemy: Opponent, contact: ContactEstimate, delivery_allowance: f32) -> Self {
        Self {
            event: PunishEvent {
                target: enemy.id,
                status: enemy.status,
                motion: enemy.motion.map(|motion| (motion.kind, motion.frame)),
            },
            ready: true,
            vulnerable_in: enemy.vulnerable_in,
            actionable_in: enemy.actionable_in,
            delivery_allowance,
            contact,
            cancellation: None,
        }
    }

    pub fn cancel_unless_current(&mut self, enemy: Opponent, scope: bool) {
        if !scope {
            self.cancellation = Some(PunishCancellation::ScopeEnded);
        } else if enemy.id != self.event.target || enemy.status != self.event.status
            || self.event.motion.is_some_and(|(kind, frame)| {
                enemy.motion.is_none_or(|motion| !crate::shared::timing::same_motion_event(
                    (self.event.target, self.event.status, kind, frame),
                    (enemy.id, enemy.status, motion.kind, motion.frame),
                ))
            })
        {
            self.cancellation = Some(PunishCancellation::TargetChanged);
        }
    }

    fn eligible(self) -> bool {
        self.ready && self.cancellation.is_none()
            && self.delivery_allowance.is_finite()
            && (0.0..=120.0).contains(&self.delivery_allowance)
            && self.contact.in_frames.is_finite()
            && (0.0..=120.0).contains(&self.contact.in_frames)
    }

    pub fn within_known_opening(self) -> bool {
        self.eligible()
            && known_opening(self.contact.in_frames, self.vulnerable_in, self.actionable_in)
    }

    /// Preserves callers that intentionally permit unknown timing bounds.
    pub fn within_vulnerability_window(self) -> bool {
        self.eligible() && self.contact.within_vulnerability_window(
            self.vulnerable_in, self.actionable_in,
        )
    }
}

fn known_opening(contact: f32, vulnerable: Option<f32>, actionable: Option<f32>) -> bool {
    matches!((vulnerable, actionable), (Some(first), Some(last))
        if first.is_finite() && last.is_finite() && first >= 0. && last > first
            && contact >= first && contact < last)
}

/// Validated native air kinetics for short movement forecasts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AirPhysics {
    pub gravity: f32,
    pub terminal_speed: f32,
}
impl AirPhysics {
    pub fn new(gravity: f32, terminal_speed: f32) -> Option<Self> {
        (gravity.is_finite()
            && (0.001..=2.0).contains(&gravity)
            && terminal_speed.is_finite()
            && (0.1..=10.0).contains(&terminal_speed))
        .then_some(Self {
            gravity,
            terminal_speed,
        })
    }

    /// Vertical displacement over a short forecast, retaining measured fast-fall speed.
    pub(crate) fn vertical_offset(self, speed: f32, frames: f32) -> f32 {
        let terminal = self.terminal_speed.max(-speed);
        let fall = frames.min(((speed + terminal) / self.gravity).max(0.));
        (speed - 0.5 * self.gravity * fall) * fall - terminal * (frames - fall)
    }
}

/// Return time to the earlier animation end or native cancel deadline.
pub fn recovery_frames(frame: f32, end: f32, cancel: f32, rate: f32) -> Option<f32> {
    if !frame.is_finite() || frame < 0.0 || !rate.is_finite() || rate <= 0.0 {
        return None;
    }
    let remaining = |deadline: f32| {
        if !deadline.is_finite() || deadline <= 0.0 {
            None
        } else if deadline <= frame {
            Some(0.0)
        } else {
            frames_until(frame, deadline, rate)
        }
    };
    match (remaining(end), remaining(cancel)) {
        (Some(end), Some(cancel)) => Some(end.min(cancel)),
        (end, cancel) => end.or(cancel),
    }
}

/// Program interpretations assembled from native timing and movement parameters.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OpponentPredictions {
    pub vulnerable_in: Option<f32>,
    pub motion: Option<MotionTiming>,
    pub air_physics: Option<AirPhysics>,
    pub actionable_in: Option<f32>,
}

/// Policy-facing opponent input: copied native fields plus derived predictions.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Opponent {
    /// battle-object ID.
    pub id: u32,
    /// native fighter status.
    pub status: i32,
    pub previous_status: i32,
    pub situation: i32,
    /// world-space position.
    pub position: [f32; 2],
    /// Aggregate native hit status, not an individual hurtbox model.
    pub vulnerable: bool,
    /// world-space velocity.
    pub velocity: [f32; 2],
    /// Only ledge policies use this fallback anchor when the fighter hangs.
    pub cliff_position: Option<[f32; 2]>,
    /// Derived vulnerability deadline from native hit status and timing.
    pub vulnerable_in: Option<f32>,
    /// Copied motion identity/frame/rate plus an optional derived remaining duration.
    pub motion: Option<MotionTiming>,
    /// Present for get-up attacks; None preserves conservative block-only behavior.
    pub attack_active: Option<bool>,
    pub air_physics: Option<AirPhysics>,
    /// Native cancel deadline, separate from intermediate jump animation ends.
    pub actionable_in: Option<f32>,
}

impl Opponent {
    /// Adds interpreted timing without changing copied identity, pose or attack fields.
    pub fn with_predictions(mut self, predictions: OpponentPredictions) -> Self {
        self.vulnerable_in = predictions.vulnerable_in;
        self.motion = predictions.motion;
        self.air_physics = predictions.air_physics;
        self.actionable_in = predictions.actionable_in;
        self
    }
}

/// Copied opponent facts shared by reaction and out-of-shield policies.
#[derive(Clone, Copy)]
pub struct ObservedOpponent {
    pub id: u32,
    pub status: i32,
    pub situation: i32,
    pub motion: u64,
    pub frame: f32,
    pub rate: f32,
    pub position: [f32; 2],
    pub velocity: [f32; 2],
    pub air_physics: Option<AirPhysics>,
    pub vulnerable_in: Option<f32>,
    pub actionable_in: Option<f32>,
}

impl ObservedOpponent {
    pub fn vulnerable_now(&self) -> bool {
        self.vulnerable_in.is_some_and(|v| v.is_finite() && v <= 0.)
    }

    /// Adds the caller's situation and recovery clock to the copied facts.
    pub fn opponent(&self, situation: i32, remaining: Option<f32>) -> Opponent {
        Opponent {
            id: self.id,
            status: self.status,
            situation,
            position: self.position,
            velocity: self.velocity,
            air_physics: self.air_physics,
            motion: Some(MotionTiming {
                kind: self.motion,
                frame: self.frame,
                rate: self.rate,
                remaining,
            }),
            vulnerable: self.vulnerable_now(),
            vulnerable_in: self.vulnerable_in,
            actionable_in: self.actionable_in,
            ..Default::default()
        }
    }
}

/// Directly copied native pose fields, with no settings or policy eligibility.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NativeFighterPose {
    pub status: i32,
    pub situation: i32,
    pub stopped: bool,
    pub motion_frame: f32,
    pub motion_kind: u64,
    pub motion_rate: f32,
    pub shield_stun_frames: Option<i32>,
}

impl NativeFighterPose {
    /// Combines copied pose with explicitly configured sequence latency.
    pub fn gameplay_context(self, sequence_input_delay: f32) -> GameplayContext {
        GameplayContext {
            gameplay: true,
            status: self.status,
            situation: self.situation,
            stopped: self.stopped,
            motion_kind: self.motion_kind,
            motion_frame: self.motion_frame,
            motion_rate: self.motion_rate,
            shield_stun_frames: self.shield_stun_frames,
            input_delay: sequence_input_delay,
            sequence_input_delay,
            ..GameplayContext::default()
        }
    }
}

/// Policy input combining copied native facts, derived eligibility, configuration,
/// and runtime input history. This is not a raw native-state snapshot.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GameplayContext {
    /// Whether the controlled fighter is currently holding an input.
    pub held: bool,
    /// Whether the controlled fighter is currently in active gameplay.
    pub gameplay: bool,
    /// Changes only on fresh physical gameplay input, never simulated output.
    pub manual_input_epoch: u64,
    /// Native readiness for this consumer's intended grounded action.
    pub can_act: bool,
    /// The assist may own inputs, including during its guard/grab/tilt animation.
    pub can_control: bool,
    /// Native hitstop: preserve an existing shield, but start no new actions.
    pub stopped: bool,
    /// The controlled fighter's current status kind.
    pub status: i32,
    /// The controlled fighter's current situation kind.
    pub situation: i32,
    /// Current animation frame. Together with the motion kind it distinguishes
    /// progress when a target holds one pose, and is part of duplicate-observation reuse.
    pub motion_frame: f32,
    /// Current motion (Hash40) identifier.
    pub motion_kind: u64,
    /// Current animation rate.
    pub motion_rate: f32,
    /// Current position in world coordinates.
    pub position: [f32; 2],
    /// Current velocity in world coordinates.
    pub velocity: [f32; 2],
    /// Native ground deceleration; None avoids assuming a stopping distance.
    pub ground_brake: Option<f32>,
    /// Selected walk input within the observed native walk and dash thresholds.
    pub walk_stick: Option<f32>,
    /// Signed fast-retreat axis after checking the extended floor path.
    pub retreat_stick: Option<f32>,
    /// Scaled reach of the selected spacing opponent.
    pub spacing_reach: Option<f32>,
    /// Facing uses its sign (+right/-left); position/velocity remain absolute
    /// world axes. Multiplying dx by facing asks if the target is in front.
    pub facing: f32,
    /// The controlled fighter's previous status kind.
    pub previous_status: i32,
    /// Whether the controlled fighter can currently perform a grab.
    pub can_grab: bool,
    /// Whether the controlled fighter can currently perform a tilt.
    pub can_tilt: bool,
    /// Direction-specific native readiness; None preserves legacy can_tilt callers.
    pub can_forward_tilt: Option<bool>,
    pub can_up_tilt: Option<bool>,
    /// Whether the controlled fighter can currently perform a down tilt.
    pub can_down_tilt: bool,
    /// Whether the controlled fighter can currently perform a down special.
    pub can_down_special: bool,
    /// Whether the controlled fighter can currently perform a dash attack.
    pub can_dash_attack: bool,
    /// Whether the controlled fighter can currently perform a down smash.
    pub can_down_smash: bool,
    /// Configured controller-delivery allowance in game frames, not network ping.
    pub input_delay: f32,
    /// Opt-in file-sequence queue compensation; captured once at acquisition.
    pub sequence_input_delay: f32,
    /// Whether the controlled fighter can currently perform a jump.
    pub can_jump: bool,
    /// Remaining native damage reaction time for a fresh airborne response.
    pub reaction_remaining: Option<f32>,
    /// Whether the controlled fighter can currently perform an air attack.
    pub can_air_attack: bool,
    /// The controlled fighter's current air physics, if applicable.
    pub air_physics: Option<AirPhysics>,
    /// The controlled fighter's short hop speed, if applicable.
    pub short_hop_speed: Option<f32>,
    /// The controlled fighter's full hop speed, if applicable.
    pub full_hop_speed: Option<f32>,
    /// The number of frames the controlled fighter is in shield stun, if applicable.
    pub shield_stun_frames: Option<i32>,
    /// A currently observed incoming attack still requires shield protection.
    pub shield_threat: bool,
    /// This response follows observed native shield damage.
    pub shield_hit: bool,
    /// A ready native guard permits a fresh response to a currently vulnerable target.
    pub shield_proximity: bool,
    /// The ID of the attacker causing the shield stun, if applicable.
    pub shield_attacker: Option<u32>,
    /// Native hit infliction during Kirby's current assisted attack.
    pub hit_confirmed: bool,
    /// Ground support along a short swept lookahead, left then right.
    pub safe_ground: [bool; 2],
}

/// Proposed controller inputs; the live adapter arbitrates and maps the request.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ControllerOutput {
    /// Whether to consume the trigger for this update.
    pub consume_trigger: bool,
    /// The desired stick position for this update, if any.
    pub stick: Option<[f32; 2]>,
    /// Buttons to hold for this update (a mask of native controller bits).
    pub requested: u32,
    /// Buttons to replace, including buttons that should currently be released.
    pub owned: u32,
    /// Preserve a committed short-hop decision with this cached output until mapped.
    pub native_short_hop: bool,
}
impl ControllerOutput {
    /// Reserve the controller for a release without replaying a stale stick or attack.
    pub fn release_press(self) -> Self {
        Self {
            requested: self.requested & crate::shared::native_input::MAPPER_ZR,
            owned: self.owned,
            ..Self::NONE
        }
    }

    /// No proposal; usable in `const` contexts where `Default` is not.
    pub const NONE: Self = Self {
        consume_trigger: false,
        stick: None,
        requested: 0,
        owned: 0,
        native_short_hop: false,
    };
}
