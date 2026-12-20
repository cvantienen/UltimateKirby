//! Game & Watch's bounded, input-only projectile defense.
//! No native writes or queued attacks.
use crate::fighters::fighter_tuning as tuning;
use crate::fighters::fighter_tuning::Tuning;
use crate::shared::observations::projectile_geometry::Hitbox;
use crate::policies::ledge_trap::SEQUENCE_BUTTONS;
use crate::shared::native_input::MAPPER_B;
use crate::shared::observations::gameplay::ControllerOutput;
use crate::shared::timing::AnimationClock;
use crate::shared::timing::AnimationSample;

/// Extra frames added to Oil Panic startup when predicting projectile contact.
const REFLECT_CONTACT_SAFETY_MARGIN_FRAMES: f32 = 2.0;
/// Largest projectile hitbox radius accepted by Oil Panic prediction.
const MAX_PROJECTILE_RADIUS: f32 = 100.0;
/// Longest projectile-contact horizon accepted by Oil Panic prediction.
const MAX_REFLECTOR_HORIZON_FRAMES: f32 = 40.0;
/// Mapper-poll limit while awaiting Oil Panic input acknowledgement.
const MAX_RECEIPT_POLL_COUNT: u8 = 24;
/// Time limit for native state to confirm Oil Panic startup.
const MAX_UNCONFIRMED_REFLECT_FRAMES: f32 = 24.0;
/// Maximum time allowed for the pre-reflector turnaround.
const MAX_TURNING_FRAMES: f32 = 2.0;
/// Maximum native frames allowed to deliver the Oil Panic input.
const MAX_UNSENT_REFLECT_FRAMES: f32 = 4.0;
/// Recently attempted shots remembered so a missed/consumed shot is not retried.
const ATTEMPT_MEMORY: usize = 32;

/// Native fighter-kind ID for Mr. Game & Watch.
pub const GAMEWATCH: i32 = crate::fighters::fighter_kinds::MR_GAME_AND_WATCH;
/// Adding a fighter requires a verified native move/resource adapter too.
pub fn supports(kind: i32) -> bool {
    crate::shared::controller::fighter_capabilities::supports(
        kind,
        crate::shared::controller::fighter_capabilities::Capability::ProjectileReflector,
    )
}

/// Mr. Game & Watch reflector timing and estimated body envelope.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Config {
    /// Native Oil Panic startup before reflection or absorption can begin.
    pub startup: f32,
    /// Extra prediction margin before projectile contact.
    pub margin: f32,
    /// Controller queue length, separate from the authored prediction margin.
    pub input_delay: u8,
    /// Maximum frames to hold one confirmed Oil Panic request.
    pub max_hold: f32,
    /// Estimated horizontal half-width of Game & Watch's body.
    pub half_width: f32,
    /// Estimated body height above Game & Watch's root.
    pub height: f32,
    /// Estimated depth allowance for off-plane projectile checks.
    pub half_depth: f32,
}
impl Config {
    /// Builds Oil Panic timing and body estimates for supported Game & Watch settings.
    pub fn for_fighter(kind: i32, values: Tuning) -> Option<Self> {
        // Explicit saved configuration, never a global/cross-fighter fallback.
        if !supports(kind) || values.0[tuning::REFLECT_DEFAULT].is_none() {
            return None;
        }
        let body = values.defense_envelope(kind);
        Some(Self {
            startup: values
                .get(tuning::REFLECT_STARTUP)
                .max(tuning::MIN_GAMEWATCH_REFLECT_STARTUP_FRAMES),
            margin: values.get(tuning::REFLECT_MARGIN),
            input_delay: 0,
            max_hold: values.get(tuning::REFLECT_MAX_HOLD),
            half_width: body.half_width,
            height: body.height,
            half_depth: body.half_depth,
        })
    }
    fn valid(self) -> bool {
        [
            self.startup,
            self.margin,
            self.max_hold,
            self.half_width,
            self.height,
            self.half_depth,
        ]
        .into_iter()
        .all(f32::is_finite)
            && self.startup >= tuning::MIN_GAMEWATCH_REFLECT_STARTUP_FRAMES
            && self.margin >= 0.
            && self.base_horizon() <= MAX_REFLECTOR_HORIZON_FRAMES
            && self.max_hold > 0.
            && self.half_width > 0.
            && self.height > 0.
            && self.half_depth > 0.
    }

    /// Apply controller latency once to the live forecast, leaving saved tuning unchanged.
    pub fn with_input_delay(mut self, frames: u8) -> Option<Self> {
        if !self.valid() { return None; }
        self.input_delay = frames;
        Some(self)
    }

    /// Keep startup timing unchanged while adapting the estimated body to native size.
    pub fn scaled_body(mut self, scale: f32) -> Option<Self> {
        [self.half_width, self.height, self.half_depth] =
            crate::shared::observations::projectile_geometry::scaled_body_dimensions(
                [self.half_width, self.height, self.half_depth], scale,
            )?;
        Some(self)
    }

    fn base_horizon(self) -> f32 {
        self.startup + self.margin + REFLECT_CONTACT_SAFETY_MARGIN_FRAMES
    }

    /// A shot from behind first needs a turn request to reach the fighter.
    /// Down+B can only be queued once the new facing is observed.
    fn turn_horizon(self) -> f32 {
        (self.horizon() + f32::from(self.input_delay)).min(MAX_REFLECTOR_HORIZON_FRAMES)
    }

    /// Frames of lead time needed to start Oil Panic before projectile contact.
    pub fn horizon(self) -> f32 {
        (self.base_horizon() + f32::from(self.input_delay)).min(MAX_REFLECTOR_HORIZON_FRAMES)
    }
}

/// Whether Game & Watch can turn and start Oil Panic from this native state.
pub fn movable(status: i32, situation: i32) -> bool {
    match situation {
        crate::fighters::native_states::situation::GROUND => {
            matches!(status, crate::fighters::native_states::status::WAIT..=crate::fighters::native_states::status::JUMP_SQUAT | crate::fighters::native_states::status::SQUAT..=crate::fighters::native_states::status::LANDING_LIGHT | crate::fighters::native_states::status::GUARD_OFF | crate::fighters::native_states::status::OTTOTTO | crate::fighters::native_states::status::OTTOTTO_WAIT)
        }
        // Ordinary jump/fall only.
        crate::fighters::native_states::situation::AIR => {
            crate::fighters::native_states::jump_or_fall(status)
        }
        _ => false,
    }
}
/// Fresh recovery input eligibility supplied by the native damage countdown.
pub fn input_ready(status: i32, situation: i32, recovery_input: bool) -> bool {
    movable(status, situation)
        || recovery_input && crate::fighters::native_states::airborne_damage(status, situation)
}
/// Any observed Oil Panic phase ends the wait for native startup.
pub fn bucket(status: i32) -> bool {
    use crate::fighters::native_states::{fighter_status, status as native};
    status == native::SPECIAL_LW
        || (fighter_status::GAMEWATCH_SPECIAL_LW_WAIT_START..=fighter_status::GAMEWATCH_SPECIAL_LW_END)
            .contains(&status)
}

/// Predicted incoming projectile contact used to time Oil Panic.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Threat {
    /// Native battle-object ID of the threatening projectile.
    pub id: u32,
    /// Projectile attack generation used to detect a reused object.
    pub generation: u32,
    /// Predicted frames until projectile contact.
    pub in_frames: f32,
    /// Horizontal direction from Game & Watch toward the projectile.
    pub direction: f32,
}
pub use crate::shared::observations::projectiles::ProjectileKey;
impl Threat {
    /// Identifies this exact projectile attack generation.
    fn key(self) -> ProjectileKey {
        ProjectileKey {
            id: self.id,
            generation: self.generation,
        }
    }
}

/// Swept capsule AABB against a configurable body envelope. Continuous slab
/// intersections cannot skip a fast straight projectile between frame samples.
/// Bounds are estimates, not a claim about the native reflector's hitbox.
pub fn predict(
    config: Config,
    origin: [f32; 3],
    velocity: [f32; 2],
    facing: f32,
    id: u32,
    hit: Hitbox,
    reflectable: bool,
    absorbable: bool,
) -> Option<Threat> {
    predict_with_air(config, origin, velocity, facing, id, hit, reflectable, absorbable, None)
}

pub fn predict_with_air(
    config: Config,
    origin: [f32; 3],
    velocity: [f32; 2],
    facing: f32,
    id: u32,
    hit: Hitbox,
    reflectable: bool,
    absorbable: bool,
    air: Option<crate::shared::observations::gameplay::AirPhysics>,
) -> Option<Threat> {
    if !config.valid() || !(reflectable || absorbable)
        || !(0.0..=MAX_PROJECTILE_RADIUS).contains(&hit.radius)
        || !facing.is_finite() || facing.abs() < 0.5
    {
        return None;
    }
    let enter = crate::shared::observations::projectile_geometry::body_contact(
        hit, origin, velocity, [config.half_width, config.height, config.half_depth],
        config.turn_horizon(),
        [air, None],
    )?;
    let center = (hit.start[0] + hit.end[0]) * 0.5 - origin[0]
        + (hit.velocity[0] - velocity[0]) * enter;
    if !center.is_finite() {
        return None;
    }
    let direction = if center.abs() < 0.1 { facing.signum() } else { center.signum() };
    if direction * facing > 0. && enter > config.horizon() {
        return None;
    }
    Some(Threat {
        id,
        generation: 0, // The native source adapter supplies the attack generation.
        in_frames: enter,
        direction,
    })
}

/// Copied Mr. Game & Watch state used to decide whether Oil Panic can be requested.
#[derive(Clone, Copy)]
pub struct Context {
    /// Observed fighter's native kind ID.
    pub kind: i32,
    /// Observed ground, air, or ledge situation.
    pub situation: i32,
    /// Observed left/right facing sign.
    pub facing: f32,
    /// Whether native transitions currently permit a special move.
    pub can_special: bool,
    /// Current Oil Panic bucket gauge.
    pub gauge: f32,
    /// Whether native animation progress is stopped.
    pub stopped: bool,
    /// Current status, motion, frame, and playback-rate sample.
    pub animation: AnimationSample,
}
/// Filter before spending the hitbox budget or ranking competing projectiles.
#[derive(Clone, Copy, Default)]
pub struct ReflectionTargets {
    pub tracked: Option<ProjectileKey>,
    attempted: [Option<ProjectileKey>; ATTEMPT_MEMORY],
    recovering: bool,
}

impl ReflectionTargets {
    pub fn accepts(&self, source: ProjectileKey, recovery_input: bool) -> bool {
        // The first actionable damage observation starts a fresh defense.
        if recovery_input && !self.recovering { return true; }
        match self.tracked {
            Some(key) => key == source,
            None => !self.attempted.contains(&Some(source)),
        }
    }
}

/// One current input owner. Delivered/expired attempts remember their native
/// attack generation. Losing arbitration does not consume an unseen attack;
/// a fresh shot on the same object can rearm on the first legal observation.
pub struct Reflector {
    /// Native animation clock used to age the current Oil Panic request.
    clock: AnimationClock,
    /// Projectile generation currently assigned to the reflector.
    target: Option<ProjectileKey>,
    /// Native tick on which the reflector request began.
    began: i64,
    /// Whether Game & Watch must turn before using Oil Panic.
    turning: bool,
    /// Whether the Oil Panic input has been delivered.
    sent: bool,
    /// Bounded retry budget for delivering the Oil Panic input.
    delivery: crate::policies::move_input::DeliveryBudget,
    /// Mapper polls spent waiting for delivery acknowledgement.
    receipt_polls: u8,
    /// Last native tick counted toward receipt acknowledgement.
    last_poll: Option<i64>,
    recovery_input: bool,
    /// Recent projectile generations that must not be retried.
    attempted: [Option<ProjectileKey>; ATTEMPT_MEMORY],
    /// Ring-buffer slot for the next remembered projectile.
    next: usize,
}
impl Default for Reflector {
    /// Starts with no active or remembered Oil Panic target.
    fn default() -> Self {
        Self::new()
    }
}
/// Owns reflection proposals while retaining projectile attempt history across cancellation.
#[derive(Default)]
pub struct Runtime {
    policy: Reflector,
    output: ControllerOutput,
}

impl Runtime {
    pub const fn new() -> Self {
        Self {
            policy: Reflector::new(),
            output: ControllerOutput::NONE,
        }
    }

    pub fn policy(&self) -> &Reflector {
        &self.policy
    }
    pub fn output(&self) -> ControllerOutput {
        self.output
    }
    pub fn clear_output(&mut self) {
        self.output = ControllerOutput::NONE;
    }
    pub fn evaluate(&mut self, sample: impl FnOnce(&mut Reflector) -> ControllerOutput) {
        self.output = sample(&mut self.policy);
    }
    pub fn cancel(&mut self) {
        self.policy.cancel();
        self.clear_output();
    }
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    pub fn missing_observation(&mut self) {
        if !self.policy.awaiting_receipt() {
            self.policy.cancel();
        }
        self.clear_output();
    }

    pub fn end_recovery(&mut self) {
        self.policy.recovery_input = false;
    }

    /// Returns whether a polled reflection reservation has completed.
    pub fn acknowledge(&mut self, tick: i64, delivered: bool, receipt_tick: Option<i64>) -> bool {
        if delivered {
            self.policy.mapped(tick);
            // Don't repeat Down + Special while waiting for the next observation.
            self.clear_output();
        }
        if let Some(tick) = receipt_tick {
            self.policy.poll_receipt(tick);
            if !self.policy.active() {
                self.clear_output();
                return true;
            }
        }
        false
    }
}

impl Reflector {
    /// Creates an idle Oil Panic state machine with no remembered projectile.
    pub const fn new() -> Self {
        Self {
            clock: AnimationClock::new(),
            target: None,
            began: 0,
            turning: false,
            sent: false,
            delivery: crate::policies::move_input::DeliveryBudget::new(),
            receipt_polls: 0,
            last_poll: None,
            recovery_input: false,
            attempted: [None; ATTEMPT_MEMORY],
            next: 0,
        }
    }
    /// Whether Oil Panic currently owns a projectile target.
    pub fn active(&self) -> bool {
        self.target.is_some()
    }
    /// Whether the mapped down-special was delivered but native startup is pending.
    pub fn awaiting_receipt(&self) -> bool {
        self.target.is_some() && self.sent
    }
    /// Battle-object ID of the projectile currently assigned to Oil Panic.
    pub fn target(&self) -> Option<u32> {
        self.target.map(|key| key.id)
    }
    pub fn targets(&self) -> ReflectionTargets {
        ReflectionTargets {
            tracked: self.target,
            attempted: self.attempted,
            recovering: self.recovery_input,
        }
    }
    /// Remembers the current projectile generation so it is not retried.
    fn remember_target(&mut self) {
        if let Some(id) = self
            .target
            .filter(|id| !self.attempted.contains(&Some(*id)))
        {
            self.attempted[self.next % ATTEMPT_MEMORY] = Some(id);
            self.next = self.next.wrapping_add(1);
        }
    }
    /// Release Oil Panic while preserving recent attempts and the current recovery window.
    pub fn cancel(&mut self) {
        self.target = None;
        self.turning = false;
        self.sent = false;
        self.delivery = crate::policies::move_input::DeliveryBudget::new();
        self.receipt_polls = 0;
        self.last_poll = None;
    }
    /// Aborts the active sequence and resets its progress.
    fn abort(&mut self) -> ControllerOutput {
        self.cancel();
        ControllerOutput::default()
    }
    /// Abort, remembering the target when a receipt poll already counted against it.
    fn abort_polled(&mut self) -> ControllerOutput {
        if self.receipt_polls > 0 {
            self.remember_target();
        }
        self.abort()
    }
    /// Last-resort receipt fence when BOTH native animation and projectile
    /// clocks are unavailable/frozen. This never advances a move or adds input.
    pub fn poll_receipt(&mut self, tick: i64) {
        // Turnaround and rejected Down + Special reports need the same
        // frozen-clock bound as the wait for native startup.
        if self.active() && self.last_poll != Some(tick) {
            self.last_poll = Some(tick);
            self.receipt_polls = self.receipt_polls.saturating_add(1);
            if self.receipt_polls >= MAX_RECEIPT_POLL_COUNT {
                self.remember_target();
                self.cancel();
            }
        }
    }
    /// Checks whether the requested input was acknowledged by the mapper.
    pub fn mapped(&mut self, tick: i64) {
        if self.target.is_some() {
            self.delivery.mapped(tick);
            if !self.sent {
                self.receipt_polls = 0;
                self.last_poll = None;
                self.remember_target();
                self.sent = true;
            }
        }
    }
    /// Advances Oil Panic targeting and emits only the controller input needed now.
    pub fn sample(
        &mut self,
        allowed: bool,
        config: Option<Config>,
        c: Context,
        threat: Option<Threat>,
    ) -> ControllerOutput {
        let Some(config) = config.filter(|config| {
            config.valid()
                && allowed
                && supports(c.kind)
                && c.gauge.is_finite()
                && (0.0..3.0).contains(&c.gauge)
                && super::valid_facing(c.facing)
        }) else {
            return self.abort();
        };
        let status = c.animation.status;
        if bucket(status) {
            self.recovery_input = false;
            return self.abort();
        }
        if c.stopped {
            return Default::default();
        }
        let recovery_input = c.can_special
            && crate::fighters::native_states::airborne_damage(status, c.situation);
        if recovery_input && !self.recovery_input {
            // A new damage episode needs a fresh defense, even against the
            // same lingering projectile generation attempted before the hit.
            self.cancel();
            self.attempted.fill(None);
            self.next = 0;
        }
        self.recovery_input = recovery_input;
        let Some(now) = self.clock.observe(c.animation, false) else {
            return self.abort();
        };
        let elapsed = now.saturating_sub(self.began) as f32;
        if self.sent {
            if !input_ready(status, c.situation, recovery_input)
                || elapsed >= MAX_UNCONFIRMED_REFLECT_FRAMES
                || self.delivery.exhausted()
            {
                return self.abort();
            }
            // Keep the mapped input's receipt reservation while the
            // projectile disappears or native startup is delayed online.
            return Default::default();
        }
        let Some(threat) = threat.filter(|t| {
            let lead = if t.direction * c.facing < 0. {
                config.turn_horizon()
            } else {
                config.horizon()
            };
            (0. ..=lead).contains(&t.in_frames)
                && t.direction.is_finite()
                && t.direction.abs() == 1.
        }) else {
            return self.abort();
        };
        if self.target.is_some() && self.target != Some(threat.key()) {
            return self.abort();
        }
        let facing = threat.direction * c.facing > 0.;
        if self.target.is_none() {
            if !self.admissible(c, threat, facing) {
                return Default::default();
            }
            self.target = Some(threat.key());
            self.began = now;
            self.turning = !facing;
        }
        // Turning and sending Down+B are separate inputs. Start the delivery
        // budget on the first observed facing confirmation, including after a gap.
        if self.turning && facing {
            self.turning = false;
            self.began = now;
            self.receipt_polls = 0;
        }
        let elapsed = now.saturating_sub(self.began) as f32;
        if elapsed > config.max_hold {
            return self.abort();
        }
        if self.turning {
            if !movable(status, c.situation)
                || c.situation != crate::fighters::native_states::situation::GROUND
                || elapsed >= MAX_TURNING_FRAMES + f32::from(config.input_delay)
            {
                return self.abort_polled();
            }
            return crate::policies::move_input::output([threat.direction * 0.6, 0.], 0);
        }
        if !facing
            || !input_ready(status, c.situation, recovery_input)
            || !c.can_special
            || elapsed >= MAX_UNSENT_REFLECT_FRAMES
            || self.delivery.exhausted()
        {
            return self.abort_polled();
        }
        ControllerOutput {
            requested: MAPPER_B,
            owned: SEQUENCE_BUTTONS,
            stick: Some([0., -1.]),
            ..Default::default()
        }
    }
    /// Start on an observed incoming shot even if the estimated contact is
    /// sooner than startup; delaying cannot improve a late defense.
    fn admissible(&self, c: Context, threat: Threat, facing: bool) -> bool {
        input_ready(c.animation.status, c.situation, c.can_special)
            && c.can_special
            && !self.attempted.contains(&Some(threat.key()))
            && (facing || c.situation == crate::fighters::native_states::situation::GROUND)
    }
}

pub use crate::shared::observations::projectiles::{Sources, SOURCE_CAPACITY};

#[cfg(test)]
#[path = "../../tests/unit/fighter_game_and_watch.rs"]
mod tests;
