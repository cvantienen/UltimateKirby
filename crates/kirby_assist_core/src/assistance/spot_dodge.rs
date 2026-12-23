//! Ordinary grab defense uses live contact when available and forecasts startup from move data.
use crate::shared::observations::projectile_geometry;
use crate::config::fighter as fighter_tuning;
use crate::fighters::native_states::{self as states, situation};
use crate::policies::move_input::{self, DeliveryBudget};
use crate::policies::defense_response::Response;
use crate::policies::reaction_rules::{automatic_target_available, forget_ended, retain_missing, Track, Tracks};
use crate::shared::native_input::MAPPER_ZR;
use crate::shared::observations::gameplay::{self, ControllerOutput};
use crate::shared::timing::{self, motion_elapsed};
// This is a contact forecast horizon, not dodge startup or intangibility data.
// A late/active grab can request defense, but input delivery cannot guarantee escape.
pub const LOOKAHEAD: f32 = 6.0;

/// The configured forecast includes the player's startup allowance.
/// Shift it only for the known controller delay, within the trusted horizon.
pub fn delivery_lookahead(frames: f32, delay: u8) -> f32 {
    // Never turn NaN into the maximum horizon via f32::min, or let
    // controller delay make an invalid configuration look valid.
    if !valid_lookahead(frames) {
        return frames;
    }
    (frames + f32::from(delay)).min(fighter_tuning::MAX_GRAB_DODGE_LOOKAHEAD_FRAMES)
}

fn valid_lookahead(frames: f32) -> bool {
    (fighter_tuning::MIN_GRAB_DODGE_LOOKAHEAD_FRAMES..=fighter_tuning::MAX_GRAB_DODGE_LOOKAHEAD_FRAMES)
        .contains(&frames)
}

pub const ESCAPE: i32 = states::ESCAPE;
#[derive(Clone, Copy)]
pub struct Context {
    pub object: u32,
    /// native fighter status.
    pub status: i32,
    pub situation: i32,
    /// native animation/motion ID.
    pub motion: u64,
    /// current native animation frame.
    pub frame: f32,
    /// native animation playback rate.
    pub rate: f32,
    pub stopped: bool,
    pub can_spot_dodge: bool,
    /// world-space position.
    pub position: [f32; 2],
    /// world-space velocity.
    pub velocity: [f32; 2],
}
/// A Down + Guard report queued during jumpsquat can become an air dodge.
pub fn ground_status(status: i32) -> bool {
    status != states::status::JUMP_SQUAT && crate::policies::reaction_rules::automatic_start_status(status)
}

pub fn observation_status(status: i32, following: bool) -> bool {
    ground_status(status) || status == ESCAPE && following
}

/// Guard readiness alone does not establish a legal spot dodge.
pub fn native_ready(status: i32, escape: bool) -> bool {
    ground_status(status) && escape
}

/// Outside hitstop only a held shield can use a stationary animation.
fn stationary_guard(context: Context) -> bool {
    crate::policies::out_of_shield::ground_grab_state(context.status) && context.rate == 0.0
}
fn valid_ground_context(context: Context) -> bool {
    context.situation == situation::GROUND
        && ground_status(context.status)
        && context.motion != timing::NO_MOTION_KIND
        && context.frame.is_finite()
        && context.frame >= 0.0
        && context.rate.is_finite()
        && (context.rate > 0.0 || stationary_guard(context) || context.stopped && context.rate == 0.)
}

fn dodge_output(delivered: bool) -> ControllerOutput {
    let mut output =
        if delivered { move_input::output([0.; 2], 0) } else { move_input::output([0.0, -1.0], MAPPER_ZR) };
    output.owned = crate::policies::ledge_trap::SEQUENCE_BUTTONS;
    output
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum GrabForecast {
    #[default]
    Estimate,
    NoContact,
    Contact(f32),
}

#[derive(Clone, Copy)]
pub struct Target {
    /// battle-object ID.
    pub id: u32,
    /// native fighter status.
    pub status: i32,
    /// native animation/motion ID.
    pub motion: u64,
    /// current native animation frame.
    pub frame: f32,
    /// native animation playback rate.
    pub rate: f32,
    /// world-space position.
    pub position: [f32; 2],
    /// world-space velocity.
    pub velocity: [f32; 2],
    /// left/right facing sign.
    pub facing: f32,
    pub first: u8,
    pub last: u8,
    pub reach: f32,
    pub forecast: GrabForecast,
}

pub type GrabTargets = [Option<Target>; crate::shared::observations::battle_objects::FIGHTER_CAPACITY];

/// Startup charts use floor-relative heights. Use the measured body center on X
/// and keep live capsule contacts independent of the fallback tuning.
pub fn startup_geometry(
    targets: &mut GrabTargets,
    position: &mut [f32; 2],
    body: impl FnOnce() -> projectile_geometry::Body,
    shape: impl FnOnce() -> Option<[f32; 2]>,
) -> [f32; 2] {
    use crate::shared::observations::projectile_geometry::Body;
    if !targets.iter().flatten().any(|t| t.forecast == GrabForecast::Estimate) {
        return [0.; 2];
    }
    let center = match body() {
        Body::Measured(bounds) => Some(bounds.origin[0]),
        Body::Unsupported => Some(position[0]),
        Body::Inactive | Body::Unknown => None,
    };
    if let Some(x) = center.filter(|x| x.is_finite()) {
        if let Some(shape) = shape() {
            position[0] = x;
            return shape;
        }
    }
    for target in targets.iter_mut().flatten() {
        if target.forecast == GrabForecast::Estimate {
            target.forecast = GrabForecast::NoContact;
        }
    }
    [0.; 2]
}

#[derive(Clone, Copy)]
struct ThreatWindow {
    lookahead: f32,
    padding: f32,
    height: f32,
}

fn is_grab_target(target: Target) -> bool {
    matches!(target.status, states::CATCH | states::CATCH_DASH | states::CATCH_TURN)
        && target.motion != timing::NO_MOTION_KIND
        && target.frame.is_finite()
        && target.frame >= 0.0
}

fn track_grabs(
    old: Tracks,
    selected_target: Option<u32>,
    targets: &[Option<Target>],
    context: Context,
    request_ready: bool,
    window: ThreatWindow,
) -> (Tracks, Option<(u32, f32)>) {
    let mut tracks = [None; crate::shared::observations::battle_objects::FIGHTER_CAPACITY];
    let mut threat: Option<(u32, f32)> = None;
    for (slot, entry) in targets.iter().take(tracks.len()).enumerate() {
        let Some(target) = *entry else {
            continue;
        };
        if !is_grab_target(target) {
            continue;
        }
        let track = Track::observe(&old, target.id, target.status, target.motion, target.frame, target.rate);
        tracks[slot] = Some(track);
        if track.used || !request_ready {
            continue;
        }
        let Some(contact) = contact_with_shape(context, target, window.lookahead, window.padding, window.height)
        else { continue };
        if threat.is_none_or(|(id, earliest)| (contact, target.id) < (earliest, id)) {
            threat = Some((target.id, contact));
        }
    }

    retain_missing(
        &mut tracks,
        old.into_iter().flatten(),
        targets.iter().flatten().map(|target| (target.id, target.status)),
        |previous| previous.used || Some(previous.id) == selected_target,
    );

    (tracks, threat)
}

/// Earliest projected contact inside the default grab window.
pub fn contact(context: Context, target: Target) -> Option<f32> {
    contact_with_lookahead(context, target, LOOKAHEAD)
}
pub fn contact_with_lookahead(context: Context, target: Target, lookahead: f32) -> Option<f32> {
    contact_with_shape(
        context,
        target,
        lookahead,
        fighter_tuning::DEFAULT_GRAB_DODGE_PADDING,
        fighter_tuning::DEFAULT_GRAB_DODGE_HEIGHT,
    )
}
pub fn contact_with_shape(
    context: Context, target: Target, lookahead: f32, padding: f32, height: f32,
) -> Option<f32> {
    if !valid_lookahead(lookahead)
        || !is_grab_target(target)
        || !target.rate.is_finite()
        || target.rate < 0.
        || target.first == 0
        || target.last < target.first
        || target.last > 120
    {
        return None;
    }
    // A live overlapping capsule is stronger evidence than catalog expiry.
    // Future contacts still need a valid remaining active window.
    if target.forecast == GrabForecast::Contact(0.) {
        return Some(0.);
    }
    if target.rate == 0. {
        return None;
    }
    let last = (f32::from(target.last) + 1.0 - target.frame) / target.rate;
    match target.forecast {
        GrabForecast::Contact(time) => {
            return ((0.0..=lookahead).contains(&time) && time < last).then_some(time)
        }
        GrabForecast::NoContact => return None,
        GrabForecast::Estimate => {}
    }
    // Authored reach is bounded before native scaling. The interval checks
    // below reject nonfinite relative positions and velocities, including overflow.
    if !(0.0..=fighter_tuning::MAX_GRAB_DODGE_PADDING).contains(&padding)
        || !(0.0..=fighter_tuning::MAX_GRAB_DODGE_HEIGHT).contains(&height)
        || !target.facing.is_finite() || target.facing.abs() < 0.5
        || !(0.01..=600.0).contains(&target.reach)
    {
        return None;
    }
    let first = ((f32::from(target.first) - target.frame) / target.rate).max(0.0);
    if first > lookahead || last <= 0.0 {
        return None;
    }
    // Intersect the active-time interval with both relative-motion slabs.
    // Sampling every half frame can step over a fast/short-lived contact.
    // Two fixed axis checks replace up to 17 sampled position checks.
    let mut interval = [first, last.min(lookahead)];
    let facing = target.facing.signum();
    let relative = [(context.position[0] - target.position[0]) * facing, context.position[1] - target.position[1]];
    let velocity = [(context.velocity[0] - target.velocity[0]) * facing, context.velocity[1] - target.velocity[1]];
    interval = clip_axis(interval, relative[0], velocity[0], -padding, target.reach + padding)?;
    interval = clip_axis(interval, relative[1], velocity[1], -height, height)?;
    // The catalog supplies reach, not native catch/hurtbox geometry. Round
    // the padded root/reach corners instead of treating every slab corner as
    // contact; this remains a conservative, root-space capsule estimate.
    let contact = capsule_contact(interval, relative, velocity, target.reach, padding, height)?;
    (contact < last).then_some(contact)
}

/// Intersect the active window with the time spent inside one spatial interval.
fn clip_axis([start, end]: [f32; 2], position: f32, speed: f32, low: f32, high: f32) -> Option<[f32; 2]> {
    if !position.is_finite() || !speed.is_finite() { return None; }
    if speed == 0. {
        return (low..=high).contains(&position).then_some([start, end]);
    }
    let a = (low - position) / speed;
    let b = (high - position) / speed;
    let enter = start.max(a.min(b));
    let leave = end.min(a.max(b));
    (enter <= leave).then_some([enter, leave])
}

fn capsule_contact(
    interval: [f32; 2],
    position: [f32; 2],
    velocity: [f32; 2],
    reach: f32,
    padding: f32,
    height: f32,
) -> Option<f32> {
    // Degenerate user-authored shapes retain their exact slab semantics.
    if padding == 0.0 || height == 0.0 {
        return Some(interval[0]);
    }
    let mut earliest = None;
    for (low, high, center) in
        [(0.0, reach, None), (-padding, 0.0, Some(0.0)), (reach, reach + padding, Some(reach))]
    {
        let Some(mut time) = clip_axis(interval, position[0], velocity[0], low, high) else { continue };
        if let Some(center) = center {
            let x = f64::from(position[0] - center) / f64::from(padding);
            let y = f64::from(position[1]) / f64::from(height);
            let vx = f64::from(velocity[0]) / f64::from(padding);
            let vy = f64::from(velocity[1]) / f64::from(height);
            let a = vx * vx + vy * vy;
            let b = 2.0 * (x * vx + y * vy);
            let c = x * x + y * y - 1.0;
            if a == 0.0 {
                if c > 0.0 {
                    continue;
                }
            } else {
                let discriminant = b * b - 4.0 * a * c;
                if discriminant < 0.0 {
                    continue;
                }
                let root = discriminant.sqrt();
                time[0] = time[0].max(((-b - root) / (2.0 * a)) as f32);
                time[1] = time[1].min(((-b + root) / (2.0 * a)) as f32);
                if time[0] > time[1] {
                    continue;
                }
            }
        }
        if earliest.is_none_or(|previous| time[0] < previous) {
            earliest = Some(time[0]);
        }
    }
    earliest
}

/// Owns the defensive dodge and configured punish proposal without merging their lifecycles.
pub type Runtime = crate::policies::OptionalRuntime<SpotDodge>;

impl Runtime {
    pub fn evaluate_punish(&mut self, sample: impl FnOnce(&mut SpotDodge) -> ControllerOutput) {
        if let Some(policy) = self.policy.as_mut() {
            let output = sample(policy);
            if output.owned != 0 {
                self.output = output;
            }
        }
    }

    /// Preserve the confirmed dodge and its original deadline, then recheck range.
    pub fn defer_initial_press(&mut self) -> bool {
        let Some(policy) = self.policy.as_mut() else { return false };
        if policy.grab_delivery_pending() || policy.up_b_delivery_started() || !policy.punish_committed() {
            return false;
        }
        policy.punish_target = policy.response.target();
        policy.response.cancel();
        self.output = self.output.release_press();
        true
    }

    pub fn suspend_automatic(&mut self, retain_defense: bool) {
        if let Some(policy) = self.policy.as_mut() {
            if !retain_defense {
                policy.cancel_pending();
            }
            policy.suspend_response();
        }
        if !retain_defense {
            self.clear_output();
        }
    }

    pub fn acknowledge_dodge(
        &mut self,
        tick: i64,
        guard_down: bool,
        punish_grab: Option<(i64, u32, u32)>,
        dodge: Option<(i64, u32)>,
    ) {
        if let Some(policy) = self.policy.as_mut() {
            if let Some((tick, target, buttons)) = punish_grab {
                if buttons & crate::shared::native_input::MAPPED_CATCH != 0 {
                    policy.mapped_grab(tick, target);
                } else if policy.follow_target() == Some(target) && policy.punish_committed() {
                    // A raw R press is not a mapped grab. Drop later recipe
                    // steps, preserving any earlier confirmed delivery.
                    policy.suspend_response();
                    self.output = ControllerOutput::NONE;
                }
            }
            policy.delivery_tick(tick);
            if let Some((tick, target)) = dodge {
                if guard_down && policy.target() == Some(target) {
                    policy.mapped_dodge(tick, target);
                    self.output = policy.output;
                } else {
                    policy.attempted_dodge(tick, target);
                }
            }
        }
    }

    pub fn acknowledge_up_special(&mut self, tick: i64, target: u32, delivered: bool) {
        if let Some(policy) = self.policy.as_mut() {
            policy.response.acknowledge_up_special(tick, target, delivered);
        }
    }

    pub fn preempt(&mut self, retain_defense: bool) {
        if let Some(policy) = self.policy.as_mut() {
            if !retain_defense {
                policy.cancel_pending();
            }
            if self.output.owned != 0 || policy.punish_pending() {
                policy.cancel_response();
            }
        }
        if !retain_defense {
            self.clear_output();
        }
    }
}

#[derive(Default)]
pub struct SpotDodge {
    object: Option<u32>,
    previous: Option<(i32, u64, f32, f32)>,
    tracks: Tracks,
    target: Option<u32>,
    age: f32,
    output: ControllerOutput,
    response: Response,
    punish_target: Option<u32>,
    dodge_attempts: DeliveryBudget,
    dodge_delivered: bool,
    punish_clock: timing::NativeAttempt,
}
impl SpotDodge {
    pub fn suspend_response(&mut self) {
        self.punish_target = None;
        self.punish_clock = Default::default();
        self.response.suspend();
    }
    /// Missing samples retain consumption; a positively observed end rearms the
    /// next native grab even when its first observed animation frame is later.
    pub fn observe_statuses<const N: usize>(&mut self, known: &[Option<(u32, i32)>; N]) {
        if self.tracks.iter().flatten().any(|track| Some(track.id) == self.target && track.ended(known)) {
            self.cancel_pending();
        }
        forget_ended(&mut self.tracks, known);
    }
    /// Cancels the response.
    pub fn cancel_response(&mut self) {
        self.response.cancel();
        self.punish_target = None;
        self.punish_clock = Default::default();
    }
    pub fn follow_target(&self) -> Option<u32> {
        self.response.target().or(self.punish_target).or(self.target)
    }
    pub fn direct_up_b(&self) -> bool {
        self.response.automatic_up_b()
    }
    pub fn up_b_delivery_started(&self) -> bool {
        self.response.up_b_delivery_started()
    }
    pub fn up_b_receipt_pending(&self) -> bool {
        self.response.up_b_receipt_pending()
    }
    pub fn awaiting_up_b(&self) -> bool {
        self.response.awaiting_up_b()
    }
    pub fn attempted_up_special(&mut self, tick: i64, target: u32) {
        self.response.attempted_up_special(tick, target);
    }
    pub fn mapped_up_special(&mut self, tick: i64, target: u32) {
        self.response.mapped_up_special(tick, target);
    }
    pub fn punish_committed(&self) -> bool {
        self.response.target().is_some()
    }
    /// A confirmed dodge and its configured follow-up are one response, even
    /// while native recovery requires an exclusive neutral packet.
    pub fn punish_pending(&self) -> bool {
        self.punish_target.is_some() || self.punish_committed()
    }
    pub fn grab_delivery_pending(&self) -> bool {
        self.response.grab_delivery_pending()
    }
    pub fn mapped_grab(&mut self, tick: i64, target: u32) {
        self.response.mapped_grab(tick, target);
    }
    pub fn delivery_tick(&mut self, tick: i64) {
        self.response.delivery_tick(tick);
        if self.dodge_delivered {
            self.dodge_attempts.record_poll(tick);
        }
    }
    pub fn needs_ground(&self) -> bool {
        self.response.needs_ground()
    }
    pub fn attack_hold(&self) -> bool {
        self.response.attack_hold()
    }
    pub fn right_stick(&self) -> Option<[f32; 2]> {
        self.response.right_stick()
    }
    pub fn walking(&self) -> bool {
        self.response.walking()
    }
    /// Keep Down+Guard stable across polls for this observation. Only native
    /// ESCAPE authorizes a punish.
    pub fn mapped_dodge(&mut self, tick: i64, target: u32) {
        if self.target == Some(target) {
            self.dodge_delivered = true;
            self.dodge_attempts.record_poll(tick);
        }
    }
    /// Rejected mapped packets still spend the bounded attempt budget; they
    /// never count as delivery, native dodge success or a punish confirmation.
    pub fn attempted_dodge(&mut self, tick: i64, target: u32) {
        if self.target == Some(target) {
            self.dodge_attempts.record_poll(tick);
        }
    }
    /// Only a delivered dodge confirmed by native ESCAPE arms the saved follow-up.
    pub fn punish_automatic(
        &mut self,
        allowed: bool,
        sequence: Option<&crate::sequence_config::Sequence>,
        settings: crate::config::settings::AssistSettings,
        context: gameplay::GameplayContext,
        follow: Option<gameplay::Opponent>,
    ) -> ControllerOutput {
        let Some(sequence) = sequence.filter(|_| allowed && context.gameplay
            && !crate::policies::ledge_trap::sequence_interrupted(context.status)) else {
            self.suspend_response();
            return self.response.sample(false, settings, context, follow);
        };
        if self.target.is_some() {
            return ControllerOutput::default();
        }
        if self.response.target().is_some() {
            return self.response.sample(true, settings, context, follow);
        }
        if self.punish_target.is_none() { return ControllerOutput::NONE; }
        let Some(enemy) = Response::locked_target(self.punish_target, context, follow, automatic_target_available) else {
            self.cancel_response();
            return ControllerOutput::default();
        };
        self.punish_clock.advance_pause(context, Some(enemy), 60);
        if context.situation != situation::GROUND || self.punish_clock.expired {
            self.cancel_response();
            return ControllerOutput::default();
        }
        if context.status == ESCAPE && !context.can_act || context.stopped {
            return ControllerOutput::default();
        }
        // This is the first recovery opportunity, not a queued future attack.
        let reaction = sequence.reaction;
        self.punish_target = None;
        if !context.can_act {
            return ControllerOutput::default();
        }
        let contact = crate::policies::opening::Contact::reaction_recipe(
            sequence,
            settings.fighter_kind,
            crate::fighters::fighter_data::standing_grab_startup(settings.fighter_kind),
            context,
            enemy,
        );
        // Preserve authored setup actions with no known strike time. For a
        // timed strike, require range at contact rather than at dodge exit.
        let in_range = if contact.startup.is_some() {
            contact.projected_range(&context, enemy, reaction.max, reaction.height, context.input_delay)
        } else {
            (enemy.position[0] - context.position[0]).abs() <= reaction.max
                && (enemy.position[1] - context.position[1]).abs() <= reaction.height
        };
        if !in_range || !self.response.start_sequence(*sequence, context, enemy) {
            return ControllerOutput::default();
        }
        self.response.sample(true, settings, context, Some(enemy))
    }
    pub fn target(&self) -> Option<u32> {
        self.target
    }
    /// Release the dodge while retaining the history of delivered grabs.
    pub fn cancel_pending(&mut self) {
        // A submitted edge may still be buffered. Never retry it after
        // cancellation, even if native success could not be observed.
        if let Some(id) = self.target.filter(|_| self.dodge_delivered) {
            self.mark_used(id);
        }
        self.target = None;
        self.previous = None;
        self.age = 0.;
        self.dodge_attempts = DeliveryBudget::new();
        self.dodge_delivered = false;
        self.output = ControllerOutput::default();
    }
    fn mark_used(&mut self, id: u32) {
        for track in self.tracks.iter_mut().flatten() {
            if track.id == id {
                track.used = true;
            }
        }
    }
    pub fn sample<const N: usize>(
        &mut self,
        enabled: bool,
        context: Context,
        targets: [Option<Target>; N],
    ) -> ControllerOutput {
        self.sample_with_lookahead(enabled, context, targets, LOOKAHEAD)
    }
    pub fn sample_with_lookahead<const N: usize>(
        &mut self,
        enabled: bool,
        context: Context,
        targets: [Option<Target>; N],
        lookahead: f32,
    ) -> ControllerOutput {
        self.sample_with_shape(
            enabled,
            context,
            targets,
            lookahead,
            fighter_tuning::DEFAULT_GRAB_DODGE_PADDING,
            fighter_tuning::DEFAULT_GRAB_DODGE_HEIGHT,
        )
    }
    /// Rank current grab contacts and advance only the selected attempt.
    pub fn sample_with_shape<const N: usize>(
        &mut self,
        enabled: bool,
        context: Context,
        targets: [Option<Target>; N],
        lookahead: f32,
        padding: f32,
        height: f32,
    ) -> ControllerOutput {
        if self.object != Some(context.object) {
            *self = Self::default();
            self.object = Some(context.object);
        }
        // A receipt belongs to one observed grab, not just the fighter ID.
        let tracked = self.target.and_then(|id| {
            let previous = self.tracks.iter().flatten().find(|track| track.id == id)?;
            let current = targets.iter().flatten().find(|target| target.id == id)?;
            Some((*previous, *current))
        });
        if tracked.is_some_and(|(previous, target)| {
            !previous.matches(target.id, target.status, target.motion, target.frame)
        }) {
            self.cancel_pending();
        }
        // Frozen native progress must not bypass the real delivery budget.
        // An observed ESCAPE still takes the acceptance path below.
        if context.status != ESCAPE && self.dodge_attempts.exhausted() {
            if let Some(id) = self.target {
                self.mark_used(id);
            }
            self.cancel_pending();
            return self.output;
        }
        if enabled && context.stopped && valid_ground_context(context) {
            // Pause both clocks. A delivered dodge must stay released after stop.
            self.previous = None;
            self.output = if self.target.is_some() { dodge_output(true) } else { ControllerOutput::NONE };
            return self.output;
        }
        // Still observe identity/progress for existing releases, but avoid
        // collision forecasts when this sample cannot request a dodge.
        let request_ready = enabled
            && !context.stopped
            && context.situation == situation::GROUND
            && ground_status(context.status)
            && context.can_spot_dodge
            && !self.grab_delivery_pending();
        let (tracks, threat) = track_grabs(
            self.tracks,
            self.target,
            &targets,
            context,
            request_ready,
            ThreatWindow { lookahead, padding, height },
        );
        self.tracks = tracks;
        if context.status == ESCAPE && context.situation == situation::GROUND {
            if let Some(id) = self.target {
                if enabled && self.dodge_delivered {
                    self.punish_target = Some(id);
                    self.punish_clock = Default::default();
                }
                self.mark_used(id);
            }
            self.cancel_pending();
            return self.output;
        }
        if !enabled || !valid_ground_context(context) {
            // No observed dodge means this grab has not been handled. A
            // temporary uninterruptible state must not suppress a later legal
            // request for the same still-threatening grab.
            self.cancel_pending();
            return self.output;
        }
        // Internal clock metadata only, not a native animation-rate write.
        // A stationary shield contributes zero progress; the existing target
        // clock below supplies real elapsed time for retries/releases.
        let rate = if stationary_guard(context) { 1.0 } else { context.rate };
        let stamp = (context.status, context.motion, context.frame, rate);
        let mut elapsed = motion_elapsed(self.previous, stamp, 0.0);
        if self.previous.is_some() && elapsed == 0.0 {
            if let Some((previous, target)) = tracked.filter(|(previous, target)| {
                previous.rate.is_finite() && previous.rate > 0. && target.rate.is_finite() && target.rate > 0.
            }) {
                elapsed = motion_elapsed(Some((previous.status, previous.motion, previous.frame, previous.rate)),
                    (target.status, target.motion, target.frame, target.rate), 0.);
            }
        }
        if !context.can_spot_dodge && !self.dodge_delivered {
            // Readiness applies to retries too. Keep this grab eligible when
            // native recovery temporarily prevents the unaccepted request.
            self.cancel_pending();
            return self.output;
        }
        // A forecast can change before delivery. Use this poll's earliest
        // valid contact immediately. A mapped dodge keeps its original target.
        if !self.dodge_delivered && self.target != threat.map(|(id, _)| id) {
            self.cancel_pending();
        }
        if let Some(id) = self.target {
            if !(0.0..=8.0).contains(&elapsed) {
                self.cancel_pending();
                return self.output;
            }
            self.previous = Some(stamp);
            self.age += elapsed;
            if self.age >= move_input::ACCEPTANCE_TIMEOUT {
                self.mark_used(id);
                self.cancel_pending();
            } else {
                // One continuous Down+Guard request. Re-flicking Down every
                // two frames can queue a second dodge behind the first online.
                // Native ESCAPE confirmation releases both sources immediately.
                let release = self.dodge_delivered
                    && (self.output.requested == 0
                        || self.age >= 1.
                        || self.dodge_attempts.reached(2)
                        || !context.can_spot_dodge
                        || !targets.iter().flatten().any(|target| target.id == id && target.rate > 0.));
                self.output = dodge_output(release);
            }
            return self.output;
        }
        self.output = ControllerOutput::default();
        if let Some((id, _)) = threat {
            // An actionable second grab takes precedence over the previous
            // dodge's punish. Never resume that punish against the new target.
            if self.punish_pending() {
                self.cancel_response();
            }
            self.target = Some(id);
            self.previous = Some(stamp);
            self.age = 0.0;
            self.dodge_attempts = DeliveryBudget::new();
            // Down+Guard requests spot dodge, with no horizontal roll input.
            self.output = dodge_output(false);
        }
        self.output
    }
}
