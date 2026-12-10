//! Constant, input-only ordinary-grab defense. Root-space geometry is an
//! approximation, not proof of collision or a guaranteed dodge online.
use crate::fighters::fighter_tuning;
use crate::shared::observations::gameplay::ControllerOutput;
use crate::shared::native_input::MAPPER_ZR;
use crate::shared::timing::motion_elapsed;
// Spot dodge becomes intangible after startup; six native frames gives the
// mapper/online queue margin without firing so early that normal dodge duration
// ends before an ordinary grab's active window.
/// `LOOKAHEAD` is a configuration value used by the Smash runtime.
pub const LOOKAHEAD: f32 = 6.0;
/// `ESCAPE` is a configuration value used by the Smash runtime.
pub const ESCAPE: i32 = crate::fighters::native_states::ESCAPE;
/// Runtime Smash data carried by `Context`.
#[derive(Clone, Copy)]
pub struct Context {
    /// Runtime object value used by Context..
    pub object: u32,
    /// native fighter status.
    pub status: i32,
    /// Runtime situation value used by Context..
    pub situation: i32,
    /// native animation/motion ID.
    pub motion: u64,
    /// current native animation frame.
    pub frame: f32,
    /// native animation playback rate.
    pub rate: f32,
    /// Runtime stopped value used by Context..
    pub stopped: bool,
    /// Runtime can spot dodge value used by Context..
    pub can_spot_dodge: bool,
    /// world-space position.
    pub position: [f32; 2],
    /// world-space velocity.
    pub velocity: [f32; 2],
}
/// Determines whether the `ground_status` condition holds.
/// Checks whether ground status.
pub fn ground_status(status: i32) -> bool {
    crate::policies::reaction_rules::automatic_start_status(status)
        || status == crate::fighters::native_states::status::JUMP_SQUAT
}
// Held shields may have a stationary animation. Only these guard states may
// use a zero motion rate; native escape readiness still gates every new request.
/// Determines whether the `stationary_guard` condition holds.
/// Checks whether stationary guard.
fn stationary_guard(c: Context) -> bool {
    matches!(
        c.status,
        crate::fighters::native_states::GUARD_ON | crate::fighters::native_states::GUARD
    ) && c.rate == 0.0
}
/// Determines whether the `valid_clock_rate` condition holds.
/// Checks whether valid clock rate.
fn valid_clock_rate(c: Context) -> bool {
    c.rate.is_finite() && (c.rate > 0.0 || stationary_guard(c))
}
/// Runtime Smash data carried by `Target`.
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
    /// Runtime first value used by Target..
    pub first: u8,
    /// Runtime last value used by Target..
    pub last: u8,
    /// Runtime reach value used by Target..
    pub reach: f32,
}
/// Runtime Smash data carried by `Track`.
#[derive(Clone, Copy)]
struct Track {
    /// battle-object ID.
    id: u32,
    /// native fighter status.
    status: i32,
    /// native animation/motion ID.
    motion: u64,
    /// current native animation frame.
    frame: f32,
    /// native animation playback rate.
    rate: f32,
    /// Runtime used value used by Track..
    used: bool,
}

/// Type alias for the `Tracks` data used by this policy.
type Tracks = [Option<Track>; crate::shared::observations::battle_objects::FIGHTER_CAPACITY];

/// Runtime Smash data carried by `ThreatWindow`.
#[derive(Clone, Copy)]
struct ThreatWindow {
    /// Runtime lookahead value used by ThreatWindow..
    lookahead: f32,
    /// Runtime padding value used by ThreatWindow..
    padding: f32,
    /// Runtime height value used by ThreatWindow..
    height: f32,
}

/// Checks whether grab target.
fn is_grab_target(target: Target) -> bool {
    matches!(
        target.status,
        crate::fighters::native_states::CATCH
            | crate::fighters::native_states::CATCH_DASH
            | crate::fighters::native_states::CATCH_TURN
    ) && target.motion != crate::shared::timing::NO_MOTION_KIND
        && target.frame.is_finite()
        && target.frame >= 0.0
}

/// Returns an optional `track_grabs` value.
/// Gets track grabs if it is available.
fn track_grabs(
    old: Tracks,
    selected_target: Option<u32>,
    targets: &[Option<Target>; 8],
    context: Context,
    request_ready: bool,
    window: ThreatWindow,
) -> (Tracks, Option<(u32, f32)>) {
    let mut tracks = [None; crate::shared::observations::battle_objects::FIGHTER_CAPACITY];
    let mut threat: Option<(u32, f32)> = None;
    for (slot, entry) in targets.iter().enumerate() {
        let Some(target) = *entry else {
            continue;
        };
        if !is_grab_target(target) {
            continue;
        }
        let used = old.iter().flatten().any(|previous| {
            previous.id == target.id
                && previous.status == target.status
                && previous.motion == target.motion
                && previous.used
        });
        tracks[slot] = Some(Track {
            id: target.id,
            status: target.status,
            motion: target.motion,
            frame: target.frame,
            rate: target.rate,
            used,
        });
        if !used && request_ready {
            if let Some(contact) = contact_with_shape(
                context,
                target,
                window.lookahead,
                window.padding,
                window.height,
            ) {
                if threat.is_none_or(|(_, earliest)| contact < earliest) {
                    threat = Some((target.id, contact));
                }
            }
        }
    }

    for previous in old
        .into_iter()
        .flatten()
        .filter(|previous| previous.used || Some(previous.id) == selected_target)
    {
        let still_tracked = tracks.iter().flatten().any(|track| track.id == previous.id);
        let status_changed = targets
            .iter()
            .flatten()
            .any(|target| target.id == previous.id && target.status != previous.status);
        if still_tracked || status_changed {
            continue;
        }
        if let Some(empty) = tracks.iter_mut().find(|track| track.is_none()) {
            *empty = Some(previous);
        }
    }

    (tracks, threat)
}

/// Checks whether the observed interaction includes contact.
/// Checks whether contact was observed.
pub fn contact(c: Context, t: Target) -> Option<f32> {
    contact_with_lookahead(c, t, LOOKAHEAD)
}
/// Returns an optional `contact_with_lookahead` value.
/// Gets contact with lookahead if it is available.
pub fn contact_with_lookahead(c: Context, t: Target, lookahead: f32) -> Option<f32> {
    contact_with_shape(
        c,
        t,
        lookahead,
        fighter_tuning::DEFAULT_GRAB_DODGE_PADDING,
        fighter_tuning::DEFAULT_GRAB_DODGE_HEIGHT,
    )
}
/// Returns an optional `contact_with_shape` value.
/// Gets contact with shape if it is available.
pub fn contact_with_shape(
    c: Context,
    t: Target,
    lookahead: f32,
    padding: f32,
    height: f32,
) -> Option<f32> {
    if !padding.is_finite()
        || !(0.0..=fighter_tuning::MAX_GRAB_DODGE_PADDING).contains(&padding)
        || !height.is_finite()
        || !(0.0..=fighter_tuning::MAX_GRAB_DODGE_HEIGHT).contains(&height)
    {
        return None;
    }
    if !lookahead.is_finite()
        || !(fighter_tuning::MIN_GRAB_DODGE_LOOKAHEAD_FRAMES
            ..=fighter_tuning::MAX_GRAB_DODGE_LOOKAHEAD_FRAMES)
            .contains(&lookahead)
    {
        return None;
    }
    if !matches!(
        t.status,
        crate::fighters::native_states::CATCH
            | crate::fighters::native_states::CATCH_DASH
            | crate::fighters::native_states::CATCH_TURN
    ) || t.motion == crate::shared::timing::NO_MOTION_KIND
        || !t.frame.is_finite()
        || t.frame < 0.0
        || !t.rate.is_finite()
        || t.rate <= 0.0
        || !t.facing.is_finite()
        || t.facing.abs() < 0.5
        || t.first == 0
        || t.last < t.first
        || t.last > 120
        || !t.reach.is_finite()
        || !(1.0..=60.0).contains(&t.reach)
        || !c
            .position
            .iter()
            .chain(c.velocity.iter())
            .chain(t.position.iter())
            .chain(t.velocity.iter())
            .all(|v| v.is_finite())
    {
        return None;
    }
    let first = ((f32::from(t.first) - t.frame) / t.rate).max(0.0);
    // Chart active frames are inclusive. Frame 7 remains active at 7.5;
    // its exclusive end is 8.0. Do not discard the last active frame early.
    let last = (f32::from(t.last) + 1.0 - t.frame) / t.rate;
    if first > lookahead || last <= 0.0 {
        return None;
    }
    // Intersect the active-time interval with both relative-motion slabs.
    // Sampling every half frame can step over a fast/short-lived contact.
    // Two fixed axis checks replace up to 17 sampled position checks.
    let mut interval = [first, last.min(lookahead)];
    let relative = [
        (c.position[0] - t.position[0]) * t.facing.signum(),
        c.position[1] - t.position[1],
    ];
    let velocity = [
        (c.velocity[0] - t.velocity[0]) * t.facing.signum(),
        c.velocity[1] - t.velocity[1],
    ];
    for (position, speed, low, high) in [
        (relative[0], velocity[0], -padding, t.reach + padding),
        (relative[1], velocity[1], -height, height),
    ] {
        if !position.is_finite() || !speed.is_finite() {
            return None;
        }
        if speed == 0.0 {
            if !(low..=high).contains(&position) {
                return None;
            }
        } else {
            let a = (low - position) / speed;
            let b = (high - position) / speed;
            interval[0] = interval[0].max(a.min(b));
            interval[1] = interval[1].min(a.max(b));
            if interval[0] > interval[1] {
                return None;
            }
        }
    }
    // The catalog supplies reach, not native catch/hurtbox geometry. Round
    // the padded root/reach corners instead of treating every slab corner as
    // contact; this remains a conservative, root-space capsule estimate.
    let contact = capsule_contact(interval, relative, velocity, t.reach, padding, height)?;
    (contact < last).then_some(contact)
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
    for (low, high, center) in [
        (0.0, reach, None),
        (-padding, 0.0, Some(0.0)),
        (reach, reach + padding, Some(reach)),
    ] {
        let mut time = interval;
        if velocity[0] == 0.0 {
            if !(low..=high).contains(&position[0]) {
                continue;
            }
        } else {
            let a = (low - position[0]) / velocity[0];
            let b = (high - position[0]) / velocity[0];
            time[0] = time[0].max(a.min(b));
            time[1] = time[1].min(a.max(b));
        }
        if time[0] > time[1] {
            continue;
        }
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
#[derive(Default)]
pub struct Runtime {
    policy: Option<SpotDodge>,
    output: ControllerOutput,
}

impl Runtime {
    pub const fn new() -> Self {
        Self {
            policy: None,
            output: ControllerOutput::NONE,
        }
    }

    pub fn policy(&self) -> Option<&SpotDodge> {
        self.policy.as_ref()
    }
    pub fn policy_mut(&mut self) -> Option<&mut SpotDodge> {
        self.policy.as_mut()
    }
    pub fn output(&self) -> ControllerOutput {
        self.output
    }

    pub fn evaluate(&mut self, sample: impl FnOnce(&mut SpotDodge) -> ControllerOutput) {
        self.output = sample(self.policy.get_or_insert_with(Default::default));
    }

    pub fn evaluate_punish(&mut self, sample: impl FnOnce(&mut SpotDodge) -> ControllerOutput) {
        if let Some(policy) = self.policy.as_mut() {
            let output = sample(policy);
            if output.owned != 0 {
                self.output = output;
            }
        }
    }

    pub fn clear_output(&mut self) {
        self.output = ControllerOutput::NONE;
    }
    pub fn reset(&mut self) {
        *self = Self::new();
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
        punish_grab: Option<(i64, u32)>,
        dodge: Option<(i64, u32)>,
    ) {
        if let Some(policy) = self.policy.as_mut() {
            if let Some((tick, target)) = punish_grab {
                policy.mapped_grab(tick, target);
            }
            policy.delivery_tick(tick);
            if let Some((tick, target)) = dodge {
                policy.attempted_dodge(tick, target);
                if guard_down {
                    policy.mapped_dodge(tick, target);
                }
            }
        }
    }

    pub fn acknowledge_up_special(&mut self, tick: i64, target: u32, delivered: bool) {
        if let Some(policy) = self.policy.as_mut() {
            policy.attempted_up_special(tick, target);
            if delivered {
                policy.mapped_up_special(tick, target);
            }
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

/// Runtime Smash data carried by `SpotDodge`.
#[derive(Default)]
pub struct SpotDodge {
    /// Runtime object value used by SpotDodge..
    object: Option<u32>,
    /// Runtime previous value used by SpotDodge..
    previous: Option<(i32, u64, f32, f32)>,
    /// Runtime tracks value used by SpotDodge..
    tracks: [Option<Track>; crate::shared::observations::battle_objects::FIGHTER_CAPACITY],
    /// selected opponent/projectile target.
    target: Option<u32>,
    /// Runtime age value used by SpotDodge..
    age: f32,
    /// controller input output.
    output: ControllerOutput,
    /// Runtime response value used by SpotDodge..
    response: crate::policies::defense_response::Response,
    /// Runtime punish target value used by SpotDodge..
    punish_target: Option<u32>,
    /// Runtime mapped value used by SpotDodge..
    mapped: u8,
    /// Runtime last mapped value used by SpotDodge..
    last_mapped: Option<i64>,
    /// Runtime dodge delivered value used by SpotDodge..
    dodge_delivered: bool,
    /// Runtime punish clock value used by SpotDodge..
    punish_clock: crate::policies::ledge_trap::NativeAttempt,
}
impl SpotDodge {
    /// Updates the `suspend_response` state using the supplied inputs.
    pub fn suspend_response(&mut self) {
        self.punish_target = None;
        self.punish_clock = Default::default();
        self.response.suspend();
    }
    /// Missing samples retain consumption; a positively observed end rearms the
    /// next native grab even when its first observed animation frame is later.
    pub fn observe_statuses<const N: usize>(&mut self, known: &[Option<(u32, i32)>; N]) {
        for track in &mut self.tracks {
            if track.is_some_and(|t| {
                known
                    .iter()
                    .flatten()
                    .any(|(id, status)| *id == t.id && *status != t.status)
            }) {
                *track = None;
            }
        }
    }
    /// Cancels the response.
    pub fn cancel_response(&mut self) {
        self.response.cancel();
        self.punish_target = None;
        self.punish_clock = Default::default();
    }
    /// Returns an optional `follow_target` value.
    pub fn follow_target(&self) -> Option<u32> {
        self.response
            .target()
            .or(self.punish_target)
            .or(self.target)
    }
    /// Determines whether the `direct_up_b` condition holds.
    pub fn direct_up_b(&self) -> bool {
        self.response.automatic_up_b()
    }
    /// Determines whether the `up_b_delivery_started` condition holds.
    pub fn up_b_delivery_started(&self) -> bool {
        self.response.up_b_delivery_started()
    }
    /// Determines whether the `up_b_receipt_pending` condition holds.
    pub fn up_b_receipt_pending(&self) -> bool {
        self.response.up_b_receipt_pending()
    }
    /// Determines whether the `awaiting_up_b` condition holds.
    pub fn awaiting_up_b(&self) -> bool {
        self.response.awaiting_up_b()
    }
    /// Updates the `attempted_up_special` state using the supplied inputs.
    pub fn attempted_up_special(&mut self, tick: i64, target: u32) {
        self.response.attempted_up_special(tick, target);
    }
    /// Updates the `mapped_up_special` state using the supplied inputs.
    pub fn mapped_up_special(&mut self, tick: i64, target: u32) {
        self.response.mapped_up_special(tick, target);
    }
    /// Determines whether the `punish_committed` condition holds.
    pub fn punish_committed(&self) -> bool {
        self.response.target().is_some()
    }
    /// A confirmed dodge and its configured follow-up are one response, even
    /// while native recovery requires an exclusive neutral packet.
    pub fn punish_pending(&self) -> bool {
        self.punish_target.is_some() || self.punish_committed()
    }
    /// Determines whether the `grab_delivery_pending` condition holds.
    pub fn grab_delivery_pending(&self) -> bool {
        self.response.grab_delivery_pending()
    }
    /// Updates the `mapped_grab` state using the supplied inputs.
    pub fn mapped_grab(&mut self, tick: i64, target: u32) {
        self.response.mapped_grab(tick, target);
    }
    /// Updates the `delivery_tick` state using the supplied inputs.
    pub fn delivery_tick(&mut self, tick: i64) {
        self.response.delivery_tick(tick);
        if self.dodge_delivered {
            self.dodge_wait_tick(tick);
        }
    }
    /// Determines whether ground.
    pub fn needs_ground(&self) -> bool {
        self.response.needs_ground()
    }
    /// Determines whether the `attack_hold` condition holds.
    pub fn attack_hold(&self) -> bool {
        self.response.attack_hold()
    }
    /// Returns an optional `right_stick` value.
    pub fn right_stick(&self) -> Option<[f32; 2]> {
        self.response.right_stick()
    }
    /// Determines whether the `walking` condition holds.
    pub fn walking(&self) -> bool {
        self.response.walking()
    }
    /// Returns the `punish_configured` result.
    pub fn punish_configured(
        &mut self,
        enabled: bool,
        can_act: bool,
        rules: Option<&crate::policies::reaction_rules::Resolved>,
        settings: crate::config::settings::AssistSettings,
        context: crate::shared::observations::gameplay::GameplayContext,
        follow: Option<crate::shared::observations::gameplay::Opponent>,
    ) -> ControllerOutput {
        if !enabled || rules.is_none() {
            self.response.cancel();
            self.punish_target = None;
            return ControllerOutput::default();
        }
        // The dodge and its configured punish share one native action owner.
        // A new dodge preempts an older punish; do not advance a hidden plan
        // that could later resume with stale attack/hold/C-stick output.
        if self.target.is_some() {
            self.cancel_response();
            return ControllerOutput::default();
        }
        if self.response.target().is_none() && self.punish_target.is_some() {
            if context.situation != crate::fighters::native_states::situation::GROUND
                || matches!(
                    context.status,
                    crate::fighters::native_states::THROW
                        ..=crate::fighters::native_states::status::DAMAGE_FALL
                            | crate::fighters::native_states::status::DEAD
                            | crate::fighters::native_states::status::REBIRTH
                )
            {
                self.punish_target = None;
            } else if can_act && !context.stopped {
                if let Some(enemy) = follow.filter(|e| Some(e.id) == self.punish_target) {
                    self.response.start(
                        rules.unwrap(),
                        crate::policies::reaction_rules::Trigger::GrabDodged,
                        context,
                        enemy,
                    );
                }
                self.punish_target = None;
            }
        }
        self.response.sample(enabled, settings, context, follow)
    }
    /// One delivered Down+Guard packet, then neutral while awaiting native
    /// ESCAPE. Delivery is not a successful dodge or authorization to punish.
    pub fn mapped_dodge(&mut self, tick: i64, target: u32) {
        if self.target == Some(target) {
            self.dodge_delivered = true;
            self.mark_used(target);
            self.dodge_wait_tick(tick);
            self.output = crate::policies::move_input::output([0.; 2], 0);
            self.output.owned = crate::policies::ledge_trap::SEQUENCE_BUTTONS;
        }
    }
    /// Rejected mapped packets still spend the bounded attempt budget; they
    /// never count as delivery, native dodge success or a punish confirmation.
    pub fn attempted_dodge(&mut self, tick: i64, target: u32) {
        if self.target == Some(target) {
            self.dodge_wait_tick(tick);
        }
    }
    /// Updates the `dodge_wait_tick` state using the supplied inputs.
    fn dodge_wait_tick(&mut self, tick: i64) {
        if self.target.is_some() && self.last_mapped != Some(tick) {
            self.mapped = self.mapped.saturating_add(1);
            self.last_mapped = Some(tick);
        }
    }
    /// A follow-up requires our own observed ESCAPE from a pending warning.
    /// It reuses the saved spot-dodge Up-B recipe; no synthetic dodge success,
    /// forced cancel, extra roster pass or per-frame sequence copy is needed.
    pub fn punish_automatic(
        &mut self,
        allowed: bool,
        sequence: Option<&crate::sequence_config::Sequence>,
        settings: crate::config::settings::AssistSettings,
        context: crate::shared::observations::gameplay::GameplayContext,
        follow: Option<crate::shared::observations::gameplay::Opponent>,
    ) -> ControllerOutput {
        if !allowed
            || sequence.is_none()
            || !context.gameplay
            || crate::policies::ledge_trap::sequence_interrupted(context.status)
        {
            self.suspend_response();
            return self.response.sample(false, settings, context, follow);
        }
        if self.target.is_some() {
            return ControllerOutput::default();
        }
        if self.response.target().is_some() {
            return self.response.sample(true, settings, context, follow);
        }
        let Some(id) = self.punish_target else {
            return ControllerOutput::default();
        };
        let Some(enemy) = follow.filter(|e| {
            e.id == id
                && e.position
                    .iter()
                    .chain(context.position.iter())
                    .all(|v| v.is_finite())
                && crate::policies::reaction_rules::automatic_target_available(e.status)
        }) else {
            self.cancel_response();
            return ControllerOutput::default();
        };
        self.punish_clock.advance_pause(context, Some(enemy), 60);
        if context.situation != crate::fighters::native_states::situation::GROUND || self.punish_clock.expired
        {
            self.cancel_response();
            return ControllerOutput::default();
        }
        if context.status == ESCAPE && !context.can_act || context.stopped {
            return ControllerOutput::default();
        }
        // This is the first recovery opportunity, not a queued future attack.
        let sequence = sequence.unwrap();
        let r = sequence.reaction;
        self.punish_target = None;
        if !context.can_act
            || (enemy.position[0] - context.position[0]).abs() > r.max
            || (enemy.position[1] - context.position[1]).abs() > r.height
        {
            return ControllerOutput::default();
        }
        if !self.response.start_sequence(*sequence, context, enemy) {
            return ControllerOutput::default();
        }
        self.response.sample(true, settings, context, Some(enemy))
    }
    /// Returns the selected target observation.
    pub fn target(&self) -> Option<u32> {
        self.target
    }
    /// Cancels the pending.
    pub fn cancel_pending(&mut self) {
        self.target = None;
        self.mapped = 0;
        self.last_mapped = None;
        self.dodge_delivered = false;
        self.output = ControllerOutput::default();
    }
    /// Marks the used.
    fn mark_used(&mut self, id: u32) {
        for track in self.tracks.iter_mut().flatten() {
            if track.id == id {
                track.used = true;
            }
        }
    }
    /// Updates the toggle state from the current button sample and match state.
    pub fn sample(
        &mut self,
        enabled: bool,
        c: Context,
        targets: [Option<Target>; 8],
    ) -> ControllerOutput {
        self.sample_with_lookahead(enabled, c, targets, LOOKAHEAD)
    }
    /// Samples the with lookahead.
    pub fn sample_with_lookahead(
        &mut self,
        enabled: bool,
        c: Context,
        targets: [Option<Target>; 8],
        lookahead: f32,
    ) -> ControllerOutput {
        self.sample_with_shape(
            enabled,
            c,
            targets,
            lookahead,
            fighter_tuning::DEFAULT_GRAB_DODGE_PADDING,
            fighter_tuning::DEFAULT_GRAB_DODGE_HEIGHT,
        )
    }
    /// Samples the with shape.
    pub fn sample_with_shape(
        &mut self,
        enabled: bool,
        c: Context,
        targets: [Option<Target>; 8],
        lookahead: f32,
        padding: f32,
        height: f32,
    ) -> ControllerOutput {
        if self.object != Some(c.object) {
            *self = Self::default();
            self.object = Some(c.object);
        }
        // Frozen native progress must not bypass the real delivery budget.
        // An observed ESCAPE still takes the acceptance path below.
        if c.status != ESCAPE && self.mapped >= 24 {
            if let Some(id) = self.target {
                self.mark_used(id);
            }
            self.cancel_pending();
            return self.output;
        }
        if enabled
            && c.stopped
            && c.situation == crate::fighters::native_states::situation::GROUND
            && ground_status(c.status)
            && c.motion != crate::shared::timing::NO_MOTION_KIND
            && c.frame.is_finite()
            && c.frame >= 0.0
            && valid_clock_rate(c)
        {
            return self.output;
        }
        let old = self.tracks;
        // Still observe identity/progress for existing releases, but avoid
        // collision forecasts when this sample cannot request a dodge.
        let request_ready = enabled
            && !c.stopped
            && c.situation == crate::fighters::native_states::situation::GROUND
            && ground_status(c.status)
            && c.can_spot_dodge
            && self.punish_target.is_none()
            && !self.response.configured_committed();
        let (tracks, threat) = track_grabs(
            old,
            self.target,
            &targets,
            c,
            request_ready,
            ThreatWindow {
                lookahead,
                padding,
                height,
            },
        );
        self.tracks = tracks;
        if c.status == ESCAPE {
            if let Some(id) = self.target {
                if enabled {
                    self.punish_target = Some(id);
                    self.punish_clock = Default::default();
                }
                self.mark_used(id);
            }
            self.cancel_pending();
            self.previous = None;
            return self.output;
        }
        if !enabled
            || c.situation != crate::fighters::native_states::situation::GROUND
            || c.motion == crate::shared::timing::NO_MOTION_KIND
            || !c.frame.is_finite()
            || c.frame < 0.0
            || !valid_clock_rate(c)
            || !ground_status(c.status)
        {
            // No observed dodge means this grab has not been handled. A
            // temporary uninterruptible state must not suppress a later legal
            // request for the same still-threatening grab.
            self.cancel_pending();
            self.previous = None;
            return self.output;
        }
        // Internal clock metadata only, not a native animation-rate write.
        // A stationary shield contributes zero progress; the existing target
        // clock below supplies real elapsed time for retries/releases.
        let rate = if stationary_guard(c) { 1.0 } else { c.rate };
        let stamp = (c.status, c.motion, c.frame, rate);
        let mut elapsed = motion_elapsed(self.previous, stamp, 0.0);
        if elapsed == 0.0 {
            if let Some(t) = targets.iter().flatten().find(|t| Some(t.id) == self.target) {
                if let Some(p) = old
                    .iter()
                    .flatten()
                    .find(|p| p.id == t.id && p.status == t.status && p.motion == t.motion)
                {
                    elapsed = motion_elapsed(
                        Some((p.status, p.motion, p.frame, p.rate)),
                        (t.status, t.motion, t.frame, t.rate),
                        0.0,
                    );
                }
            }
        }
        self.previous = Some(stamp);
        if !elapsed.is_finite() || !(0.0..=8.0).contains(&elapsed) {
            self.cancel_pending();
            return self.output;
        }
        if !c.can_spot_dodge && !self.dodge_delivered {
            // Readiness applies to retries too. Keep this grab eligible when
            // native recovery temporarily prevents the unaccepted request.
            self.cancel_pending();
            self.previous = None;
            return self.output;
        }
        if let Some(id) = self.target {
            self.age += elapsed;
            if self.age >= crate::policies::move_input::ACCEPTANCE_TIMEOUT
                || self.mapped >= 24
                // A delivered packet awaits native confirmation, not another
                // forecast. Target loss must not discard its bounded receipt.
                || !self.dodge_delivered
                    && !targets.iter().flatten().any(|t| {
                        t.id == id && contact_with_shape(c, *t, lookahead, padding, height).is_some()
                    })
            {
                // Only exhaust an attempt after its bounded delivery budget.
                // A changed forecast may become threatening again before the
                // grab ends; native ESCAPE is the actual acceptance signal.
                if self.age >= crate::policies::move_input::ACCEPTANCE_TIMEOUT || self.mapped >= 24 {
                    self.mark_used(id);
                }
                self.cancel_pending();
            } else if self.dodge_delivered {
                self.output = crate::policies::move_input::output([0.; 2], 0);
                self.output.owned = crate::policies::ledge_trap::SEQUENCE_BUTTONS;
            } else {
                // One continuous Down+Guard request. Re-flicking Down every
                // two frames can queue a second dodge behind the first online.
                // Native ESCAPE confirmation releases both sources immediately.
                self.output = crate::policies::move_input::output([0.0, -1.0], MAPPER_ZR);
                self.output.owned = crate::policies::ledge_trap::SEQUENCE_BUTTONS;
            }
            return self.output;
        }
        self.output = ControllerOutput::default();
        if let Some((id, _)) = threat {
            self.target = Some(id);
            self.age = 0.0;
            self.mapped = 0;
            self.last_mapped = None;
            // Down+Guard requests spot dodge, with no horizontal roll input.
            self.output = crate::policies::move_input::output([0.0, -1.0], MAPPER_ZR);
            self.output.owned = crate::policies::ledge_trap::SEQUENCE_BUTTONS;
        }
        self.output
    }
}
pub mod roll_read {
    //! Shared copied opponent facts used by reaction and out-of-shield policies.

    /// `ESCAPE_F` is a configuration value used by the Smash runtime.
    pub const ESCAPE_F: i32 = crate::fighters::native_states::ESCAPE_F;
    /// `ESCAPE_B` is a configuration value used by the Smash runtime.
    pub const ESCAPE_B: i32 = crate::fighters::native_states::ESCAPE_B;

    /// Runtime Smash data carried by `Target`.
    #[derive(Clone, Copy)]
    pub struct Target {
        /// battle-object ID.
        pub id: u32,
        /// native fighter status.
        pub status: i32,
        /// Copied native ground/air situation.
        pub situation: i32,
        /// Copied native motion identity for the configurable rule clock.
        pub motion: u64,
        /// current native animation frame.
        pub frame: f32,
        /// native animation playback rate.
        pub rate: f32,
        /// world-space position.
        pub position: [f32; 2],
        /// Runtime velocity x value used by Target..
        pub velocity_x: f32,
        /// Runtime vulnerable in value used by Target..
        pub vulnerable_in: Option<f32>,
        /// Runtime actionable in value used by Target..
        pub actionable_in: Option<f32>,
    }
    impl Target {
        /// Determines whether the `vulnerable_now` condition holds.
        pub fn vulnerable_now(&self) -> bool {
            self.vulnerable_in.is_some_and(|v| v.is_finite() && v <= 0.)
        }
        /// Copied facts as an `Opponent`. The caller knows the actor's native
        /// situation and which recovery clock, if any, applies.
        pub(crate) fn opponent(
            &self,
            situation: i32,
            remaining: Option<f32>,
        ) -> crate::shared::observations::gameplay::Opponent {
            crate::shared::observations::gameplay::Opponent {
                id: self.id,
                status: self.status,
                situation,
                position: self.position,
                velocity: [self.velocity_x, 0.],
                motion: Some(crate::shared::observations::gameplay::MotionTiming {
                    kind: self.motion,
                    frame: self.frame,
                    rate: self.rate,
                    remaining,
                }),
                vulnerable: self.vulnerable_now(),
                vulnerable_in: self.vulnerable_in,
                ..Default::default()
            }
        }
    }
}
