//! Small revision-built observation metadata; no per-poll tape copies/scans.
use super::*;
use crate::policies::move_input::finite_positions;
use crate::policies::move_input::UpBVerdict;

/// Runtime Smash data carried by `SimpleStart`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SimpleStart {
    pub distance: f32,
    pub height: f32,
    pub up_special: bool,
}

/// Determines whether ground.
/// Checks whether ground.
pub(super) fn needs_ground(sequence: &Sequence) -> bool {
    sequence.actions().iter().any(|action| {
        matches!(
            action,
            Action::Chase { .. }
                | Action::Walk { .. }
                | Action::Run { .. }
                | Action::Approach {
                    airborne: false,
                    ..
                }
        )
    })
}

impl Resolved {
    pub fn automatic_needs_up_special(&self, enabled_events: u8) -> bool {
        self.automatic_up_special & enabled_events != 0
    }
    pub fn simple_starts(&self) -> [Option<SimpleStart>; 3] {
        self.simple_starts
    }

    /// Automatic grabs, their backup and grab-dodge punishment have independent
    /// switches. Their movement checks must not depend on Auto-react's toggle.
    pub fn automatic_ground_watch(&self, enabled_events: u8) -> Option<(f32, f32)> {
        if enabled_events == 0 {
            return None;
        }
        let mut result: Option<(f32, f32)> = None;
        for (index, watch) in self.automatic_ground.iter().enumerate() {
            if enabled_events & (1 << index) == 0 {
                continue;
            }
            if let Some((distance, height)) = watch {
                let previous = result.unwrap_or((0., 0.));
                result = Some((previous.0.max(*distance), previous.1.max(*height)));
            }
        }
        result
    }
}

/// Native Up-B availability remains specific to Up-B recipes. Ordinary custom
/// responses use grounded control readiness, with a lazy shield-readiness query
/// only for an in-range candidate. All native queries happen before STATE locks.
pub fn simple_readiness(
    starts: [Option<SimpleStart>; 3],
    c: GameplayContext,
    targets: &[Option<Target>; 8],
    mut shield_ready: impl FnMut() -> bool,
) -> [bool; 3] {
    let mut result = [false; 3];
    if !c.gameplay
        || !(automatic_start_allowed(c.status, c.situation, c.stopped, false) || airborne_ready(c))
        || starts.iter().all(Option::is_none)
    {
        return result;
    }
    let mut shield = None;
    for target in targets.iter().flatten() {
        let Some(event) = event(target.status) else {
            continue;
        };
        let Some(start) = starts[event] else {
            continue;
        };
        if result[event]
            || !target.frame.is_finite()
            || target.frame < 0.
            || !target.rate.is_finite()
            || target.rate < 0.
            || !target
                .position
                .iter()
                .chain(c.position.iter())
                .all(|v| v.is_finite())
        {
            continue;
        }
        let reach = [start.distance, start.height];
        let inside = (target.position[0] - c.position[0]).abs() <= start.distance
            && (target.position[1] - c.position[1]).abs() <= start.height;
        if !inside && !target.actionable_in.is_some_and(|time| {
            crate::policies::auto_spacing::proximity_entry(
                c, target.opponent(target.situation, Some(time)), time, reach,
            ).is_some()
        }) {
            continue;
        }
        result[event] = if start.up_special {
            c.can_act || airborne_ready(c)
        } else if crate::policies::out_of_shield::ground_grab_state(c.status) && !c.can_act
        {
            *shield.get_or_insert_with(&mut shield_ready)
        } else {
            true
        };
    }
    result
}

/// No engine is created for an unconfigured fighter/event group. Existing
/// engines are borrowed in place instead of taken and rebuilt every poll.
pub fn sample_optional_simple(
    engine: &mut Option<Box<Engine>>,
    allowed: bool,
    rules: Option<&Resolved>,
    settings: AssistSettings,
    c: GameplayContext,
    targets: [Option<Target>; 8],
    follow: Option<Opponent>,
    readiness: [bool; 3],
) -> ControllerOutput {
    let Some(rules) = rules.filter(|rules| rules.has_simple_events()) else {
        *engine = None;
        return ControllerOutput::default();
    };
    if engine.is_none() && (!allowed || !readiness.into_iter().any(|ready| ready)) {
        return ControllerOutput::default();
    }
    engine
        .get_or_insert_with(Box::<Engine>::default)
        .sample_simple_ready(allowed, rules, settings, c, targets, follow, readiness)
}

/// Maps a native status to the roll, spot dodge, or air dodge recipe slot.
pub fn event(status: i32) -> Option<usize> {
    match status {
        crate::fighters::native_states::ESCAPE_F
        | crate::fighters::native_states::ESCAPE_B
        | crate::fighters::native_states::status::PASSIVE_FB
        | crate::fighters::native_states::status::DOWN_STAND_FB => Some(0),
        crate::fighters::native_states::ESCAPE => Some(1),
        crate::fighters::native_states::ESCAPE_AIR | crate::fighters::native_states::ESCAPE_AIR_SLIDE => Some(2),
        _ => None,
    }
}

pub fn airborne_sequence(sequence: &Sequence) -> bool {
    use crate::sequence_config::Action;
    !sequence.ground_only
        && sequence.actions().iter().all(|action| match action {
            Action::Input { buttons, .. }
            | Action::OpponentInput { buttons, .. }
            | Action::Controller { buttons, .. }
            | Action::Tap { buttons, .. } => buttons & crate::shared::native_input::MAPPER_R == 0,
            Action::Wait(_) | Action::CStick { .. } | Action::Empty => true,
            _ => false,
        })
}

fn airborne_ready(c: GameplayContext) -> bool {
    c.can_air_attack
        && !c.stopped
        && c.situation == crate::fighters::native_states::situation::AIR
        && (crate::fighters::native_states::jump_or_fall(c.status)
            || crate::fighters::native_states::airborne_damage_input(c.status, c.situation, Some(0.)))
}

/// Whether a sequence begins with an immediate upward special input.
pub(super) fn starts_up_b(sequence: &Sequence) -> bool {
    matches!(sequence.actions().first(),
        Some(crate::sequence_config::Action::Input{buttons,stick,..}
            |crate::sequence_config::Action::OpponentInput{buttons,stick,..}
            |crate::sequence_config::Action::Controller{buttons,stick,..})
            if *buttons==crate::shared::native_input::MAPPER_B && stick[1]>0.5)
}

impl Engine {
    /// Observes the simple events.
    pub(super) fn observe_simple_events(&mut self, targets: &[Option<Target>; 8]) {
        self.observe_events(targets, |t| event(t.status).is_some());
    }

    fn simple_candidate<'a>(
        &self,
        rules: &'a Resolved,
        c: GameplayContext,
        targets: &[Option<Target>; 8],
        readiness: [bool; 3],
    ) -> Option<(usize, &'a Sequence)> {
        let ready_now =
            automatic_start_allowed(c.status, c.situation, c.stopped, false) || airborne_ready(c);
        if !c.gameplay || !ready_now || !readiness.into_iter().any(|ready| ready) {
            return None;
        }
        for (i, t) in targets.iter().enumerate() {
            let Some(t) = t.filter(|t| {
                t.frame.is_finite()
                    && t.frame >= 0.
                    && t.rate.is_finite()
                    && t.rate >= 0.
                    && t.position.iter().all(|v| v.is_finite())
            }) else {
                continue;
            };
            if self
                .tracks
                .iter()
                .flatten()
                .any(|track| track.continues(&t) && track.used)
            {
                continue;
            }
            let Some(sequence) = event(t.status)
                .filter(|event| readiness[*event])
                .and_then(|event| rules.simple_sequence(event))
            else {
                continue;
            };
            if c.situation == crate::fighters::native_states::situation::AIR && !airborne_sequence(sequence) {
                continue;
            }
            let d = (t.position[0] - c.position[0]).abs();
            let r = sequence.reaction;
            // A controllable moving status can hand its buttons/stick to the
            // reaction on this observation; native move startup remains native.
            // The first observed eligible event owns the response, rather than
            // a later, closer target stealing the event.
            if crate::policies::opening::Contact::offensive(sequence)
                || d.is_finite() && d <= r.max && (t.position[1] - c.position[1]).abs() <= r.height
            {
                return Some((i, sequence));
            }
        }
        None
    }

    /// Only a usable immediate Up-B may replace an unaccepted automatic grab.
    fn prefers_simple_up_b(
        &self,
        rules: &Resolved,
        kind: i32,
        c: GameplayContext,
        readiness: [bool; 3],
        targets: &[Option<Target>; 8],
        follow: Option<Opponent>,
    ) -> bool {
        if self.plan.is_some() || !c.can_act || follow.is_some_and(|e| {
            matches!(e.status, crate::fighters::native_states::status::CLIFF_CATCH_MOVE
                ..=crate::fighters::native_states::status::CLIFF_WAIT)
        }) {
            return false;
        }
        let eligible = targets.map(|target| target.filter(|t| {
            event(t.status).and_then(|event| rules.simple_sequence(event)).is_some_and(|sequence| {
                Self::simple_rejection(kind, c, t, sequence).is_none()
            })
        }));
        self.simple_candidate(rules, c, &eligible, readiness)
            .is_some_and(|(_, sequence)| sequence.start_delay == 0 && starts_up_b(sequence))
    }

    /// Yield an uncommitted shield grab before R is delivered.
    /// The caller clears cached grab output before sampling the reaction.
    pub fn preempt_automatic_grab(
        &self,
        allowed: bool,
        rules: &Resolved,
        kind: i32,
        c: GameplayContext,
        readiness: [bool; 3],
        targets: &[Option<Target>; 8],
        follow: Option<Opponent>,
        grab: &mut crate::policies::out_of_shield::OutOfShield,
        ownership: &mut crate::shared::controller::action_owner::ActionOwnership,
    ) -> bool {
        use crate::shared::controller::action_owner::Owner;
        let admitted = ownership.allows(Owner::RollRead);
        if !allowed
            || !grab.automatic_grab_pending()
            || grab.grab_delivery_pending()
            || !admitted
            || !self.prefers_simple_up_b(rules, kind, c, readiness, targets, follow)
        {
            return false;
        }
        grab.cancel_pending();
        true
    }

    /// Samples an automatic simple reaction.
    pub fn sample_simple(
        &mut self,
        allowed: bool,
        rules: &Resolved,
        settings: AssistSettings,
        c: GameplayContext,
        targets: [Option<Target>; 8],
        follow: Option<Opponent>,
    ) -> ControllerOutput {
        self.sample_simple_ready(allowed, rules, settings, c, targets, follow, [c.can_act; 3])
    }

    /// Preemption ends committed playback, not fresh events that never acquired it.
    fn cancel_output(&mut self) -> ControllerOutput {
        self.suspend();
        ControllerOutput::default()
    }

    /// Samples a simple reaction using the supplied native readiness snapshot.
    pub fn sample_simple_ready(
        &mut self,
        allowed: bool,
        rules: &Resolved,
        settings: AssistSettings,
        mut c: GameplayContext,
        targets: [Option<Target>; 8],
        mut follow: Option<Opponent>,
        readiness: [bool; 3],
    ) -> ControllerOutput {
        if follow.is_some_and(|enemy| {
            Some(enemy.id) == self.target
                && !automatic_target_available(enemy.status)
                && !automatic_follow_target_available(enemy.status)
                && (self.up_b.receipt_pending()
                    || self.plan.as_ref().is_some_and(|plan| !plan.inputs_only()))
        }) {
            self.cancel_output();
            self.feedback = Feedback::MissingTarget;
            return ControllerOutput::default();
        }
        if !c.gameplay {
            self.cancel();
            self.tracks = [None; crate::shared::observations::battle_objects::FIGHTER_CAPACITY];
            return ControllerOutput::default();
        }
        // A live event can become usable after shieldstun or recovery.
        if !c.stopped {
            self.observe_simple_events(&targets);
        }
        if !allowed {
            return self.cancel_output();
        }
        if self.plan.is_none() {
            self.feedback = Feedback::Watching;
            if let Some(enemy) = self.admit_simple(rules, settings.fighter_kind, c, &targets, readiness) {
                follow = Some(enemy);
            }
        }
        if self.plan.is_none() {
            return ControllerOutput::default();
        }
        if self.up_b.armed() && !self.advance_up_b(settings, c, follow) {
            return ControllerOutput::default();
        }
        let enemy = follow.filter(|e| {
            Some(e.id) == self.target && automatic_follow_target_available(e.status)
        });
        let Some(plan) = self.plan.as_mut() else {
            return ControllerOutput::default();
        };
        if enemy.is_none() && !plan.inputs_only() {
            self.cancel();
            self.feedback = Feedback::MissingTarget;
            return ControllerOutput::default();
        }
        c.held = true;
        // Admission required immediate native Up-B readiness. Never reserve
        // or neutralize controls waiting for our own dodge/shield recovery.
        let output = plan.sample(settings, c, enemy, None, 0.);
        match self.up_b.after_sample(false, output.requested) {
            UpBVerdict::Wait => return ControllerOutput::default(),
            UpBVerdict::Cancel => {
                self.cancel();
                return ControllerOutput::default();
            }
            UpBVerdict::Continue | UpBVerdict::Confirm => {}
        }
        if plan.finished() {
            self.feedback = if plan.completion_reason() == Some("completed") {
                Feedback::Finished
            } else {
                Feedback::Cancelled
            };
            self.up_b.disarm();
            self.plan = None;
            self.target = None;
        }
        output
    }

    fn simple_rejection(kind: i32, c: GameplayContext, t: &Target, sequence: &Sequence) -> Option<Feedback> {
        if !crate::policies::opening::Contact::offensive(sequence) { return None; }
        let enemy = t.opponent(t.situation, t.actionable_in);
        let contact = crate::policies::opening::Contact::reaction_recipe(
            sequence, kind, crate::fighters::fighter_data::ordinary_grab(
                kind, crate::fighters::native_states::status::CATCH,
            ).map(|grab| f32::from(grab.first)), c, enemy,
        );
        // A frozen pose can still have a known recovery window. Do not
        // extrapolate stale travel through that pose.
        if t.rate == 0. && t.velocity != [0.; 2] {
            Some(Feedback::UnknownTiming)
        } else if c.shield_threat {
            Some(Feedback::IncomingThreat)
        } else if contact.startup.is_none() {
            Some(Feedback::UnknownTiming)
        } else if !contact.opportunity(enemy, c.input_delay, 0., false)
            .is_some_and(|mut opportunity| {
                opportunity.cancel_unless_current(enemy, c.gameplay);
                opportunity.within_known_opening()
            }) {
            Some(Feedback::Opening)
        } else if !contact.projected_range(c.position, c.velocity, enemy,
            sequence.reaction.max, sequence.reaction.height, c.input_delay) {
            Some(Feedback::Range)
        } else { None }
    }

    /// Commit the first ready, unconsumed event.
    fn admit_simple(
        &mut self,
        rules: &Resolved,
        kind: i32,
        c: GameplayContext,
        targets: &[Option<Target>; 8],
        readiness: [bool; 3],
    ) -> Option<Opponent> {
        let eligible = targets.map(|target| target.filter(|t| {
            let Some(sequence) = event(t.status).and_then(|event| rules.simple_sequence(event)) else {
                return false;
            };
            if !event(t.status).is_some_and(|event| readiness[event]) {
                self.feedback = Feedback::Readiness;
                return false;
            }
            if let Some(reason) = Self::simple_rejection(kind, c, t, sequence) {
                self.feedback = reason;
                false
            } else { true }
        }));
        let (i, sequence) = self.simple_candidate(rules, c, &eligible, readiness)?;
        // Copy the winning tape once, not once for every candidate.
        let mut sequence = *sequence;
        let t = targets[i].unwrap();
        if let Some(track) = self
            .tracks
            .iter_mut()
            .flatten()
            .find(|track| track.id == t.id)
        {
            track.used = true;
        }
        sequence.while_held = false;
        // Grounded is an admission condition, not a reason to release
        // ownership halfway through a special move.
        if starts_up_b(&sequence) && c.situation == crate::fighters::native_states::situation::GROUND {
            sequence.ground_only = false;
            self.up_b.arm(c, false);
        } else {
            self.up_b.disarm();
        }
        // These three event families have known native situations. Keep
        // first-frame conditional checks consistent with the subsequent
        // read-only follow sample.
        let situation = if matches!(
            t.status,
            crate::fighters::native_states::ESCAPE_AIR | crate::fighters::native_states::ESCAPE_AIR_SLIDE
        ) {
            crate::fighters::native_states::situation::AIR
        } else {
            crate::fighters::native_states::situation::GROUND
        };
        let enemy = t.opponent(situation, None);
        self.target = Some(t.id);
        let mut plan = automatic_plan(sequence, enemy);
        if airborne_ready(c) {
            plan.allow_airborne_recovery();
        }
        self.plan = Some(plan);
        Some(enemy)
    }

    /// Native confirmation and lifecycle of an automatic direct Up-B.
    fn advance_up_b(
        &mut self,
        settings: AssistSettings,
        c: GameplayContext,
        follow: Option<Opponent>,
    ) -> bool {
        let tracked = follow.filter(|e| Some(e.id) == self.target);
        if self.up_b.receipt_pending()
            && !tracked.is_some_and(|e| finite_positions(e.position, c.position))
        {
            self.cancel();
            return false;
        }
        match self.up_b.advance(c, settings.fighter_kind) {
            UpBVerdict::Cancel => {
                self.cancel();
                false
            }
            UpBVerdict::Wait => false,
            UpBVerdict::Confirm => {
                if let (Some(plan), Some(enemy)) = (self.plan.as_mut(), tracked) {
                    plan.confirm_initial_up_b(c, enemy);
                }
                true
            }
            UpBVerdict::Continue => true,
        }
    }
}
