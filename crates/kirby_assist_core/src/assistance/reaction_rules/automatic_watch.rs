//! Small revision-built observation metadata; no per-poll tape copies/scans.
use crate::fighters::native_states::{self, situation, status};
use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SimpleStart {
    pub distance: f32,
    pub height: f32,
    pub up_special: bool,
    pub ground_transition: Option<i32>,
}

/// Only gate the immediate first report. Delayed steps and authored
/// movement have their own clocks, and must not use today's permissions.
pub(super) fn first_ground_transition(sequence: &Sequence) -> Option<i32> {
    use native_states::transition_terms::*;
    use crate::shared::native_input::{MAPPER_A, SEQUENCE_JUMP_BUTTONS};
    if sequence.start_delay != 0 { return None; }
    let actions = sequence.actions();
    let action = *actions.first()?;
    let first = action.literal_input()?;
    let (buttons, stick, right, _) = first;
    // A single neutral report resets a held direction (including idle
    // crouch). Check the smash before taking over for that reset.
    let strike = if first == (0, [0.; 2], [0.; 2], 1) {
        actions.get(1)?.literal_input()?
    } else {
        first
    };
    match strike {
        (MAPPER_A, [0., -1.], [0., 0.], _) => return Some(CONT_ATTACK_LW4_START),
        (MAPPER_A, [0., 1.], [0., 0.], _) => return Some(CONT_ATTACK_HI4_START),
        (MAPPER_A, [1. | -1., 0.], [0., 0.], _) => return Some(CONT_ATTACK_S4_START),
        _ => {}
    }
    if buttons & SEQUENCE_JUMP_BUTTONS != 0 { return Some(CONT_JUMP_SQUAT_BUTTON); }
    if action.requests_grab() { return Some(CONT_CATCH); }
    if buttons != MAPPER_A || right != [0.; 2] { return None; }
    let [x, y] = stick;
    // A full flick may instead be a smash. Do not classify it as a tilt.
    match x.abs().max(y.abs()) {
        strength if strength < 0.2 => Some(CONT_ATTACK),
        strength if !(0.3..=0.7).contains(&strength) => None,
        _ if x.abs() > y.abs() => Some(CONT_ATTACK_S3),
        _ if y < 0. => Some(CONT_ATTACK_LW3),
        _ => Some(CONT_ATTACK_HI3),
    }
}

impl Resolved {
    pub fn automatic_needs_up_special(&self, enabled_events: u8) -> bool {
        self.automatic_up_special & enabled_events != 0
    }
    pub fn simple_starts(&self) -> [Option<SimpleStart>; 3] {
        std::array::from_fn(|index| self.events[index].map(|recipe| recipe.start))
    }

    /// Automatic grabs, their backup and grab-dodge punishment have independent
    /// switches. Their movement checks must not depend on Auto-react's toggle.
    pub fn automatic_ground_watch(&self, enabled_events: u8) -> Option<(f32, f32)> {
        self.events.iter().enumerate().filter_map(|(index, recipe)| {
            let recipe = recipe.as_ref()?;
            (recipe.ground && enabled_events & (1 << index) != 0)
                .then_some((recipe.start.distance, recipe.start.height))
        }).reduce(|(x, y), (distance, height)| (x.max(distance), y.max(height)))
    }
}

/// Native Up-B availability remains specific to Up-B recipes. Ordinary custom
/// responses use grounded control readiness, with a lazy shield-readiness query
/// only for an in-range candidate. All native queries happen before STATE locks.
pub fn simple_readiness(
    starts: [Option<SimpleStart>; 3],
    context: GameplayContext,
    targets: &[Option<Target>; 8],
    mut shield_ready: impl FnMut() -> bool,
) -> [bool; 3] {
    let mut result = [false; 3];
    let airborne = airborne_ready(context);
    if !context.gameplay
        || !context.position.iter().all(|v| v.is_finite())
        || !(automatic_start_allowed(context.status, context.situation, context.stopped, false) || airborne)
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
        if result[event] || !valid_event(target) {
            continue;
        }
        let reach = [start.distance, start.height];
        let inside = (target.position[0] - context.position[0]).abs() <= start.distance
            && (target.position[1] - context.position[1]).abs() <= start.height;
        if !inside && !target.actionable_in.is_some_and(|time| {
            crate::policies::auto_spacing::proximity_entry(
                context, target.opponent(target.situation, Some(time)), time, reach,
            ).is_some()
        }) {
            continue;
        }
        result[event] = if start.up_special {
            context.can_act || airborne
        } else if crate::policies::out_of_shield::ground_grab_state(context.status) {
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
    context: GameplayContext,
    targets: [Option<Target>; 8],
    follow: Option<Opponent>,
    readiness: [bool; 3],
) -> ControllerOutput {
    let Some(rules) = rules.filter(|rules| rules.has_simple_events()) else {
        // Missing configuration clears policy state, not its startup allocation.
        if let Some(engine) = engine.as_mut() {
            **engine = Engine::default();
        }
        return ControllerOutput::default();
    };
    if engine.is_none() && (!allowed || !readiness.into_iter().any(|ready| ready)) {
        return ControllerOutput::default();
    }
    engine
        .get_or_insert_with(Box::<Engine>::default)
        .sample_simple_ready(allowed, rules, settings, context, targets, follow, readiness)
}

/// Maps a native status to the roll, spot dodge, or air dodge recipe slot.
pub fn event(status: i32) -> Option<usize> {
    match status {
        native_states::ESCAPE_F
        | native_states::ESCAPE_B
        | status::PASSIVE_FB
        | status::DOWN_STAND_FB => Some(0),
        native_states::ESCAPE => Some(1),
        native_states::ESCAPE_AIR | native_states::ESCAPE_AIR_SLIDE => Some(2),
        _ => None,
    }
}

pub fn airborne_sequence(sequence: &Sequence) -> bool {
    use crate::sequence_config::Action;
    !sequence.ground_only
        && sequence.actions().iter().all(|action| {
            matches!(action, Action::Wait(_) | Action::Empty)
                || action.literal_input().is_some() && !action.requests_grab()
        })
}

fn airborne_ready(context: GameplayContext) -> bool {
    context.can_air_attack
        && !context.stopped
        && context.situation == situation::AIR
        && (native_states::jump_or_fall(context.status)
            || native_states::airborne_damage_input(context.status, context.situation, context.reaction_remaining))
}

/// Whether a sequence begins with an immediate upward special input.
pub fn starts_direct_up_b(sequence: &Sequence) -> bool {
    sequence.actions().first().and_then(|a| a.held_input())
        .is_some_and(|(buttons, stick, ..)| buttons == crate::shared::native_input::MAPPER_B && stick[1] > 0.5)
}

impl Engine {
    /// Observes the simple events.
    pub(super) fn observe_simple_events(&mut self, targets: &[Option<Target>; 8]) {
        self.observe_events(targets, |t| event(t.status).is_some());
    }

    /// Keep roster order. A second actor cannot steal an already eligible event.
    fn simple_candidate<'a>(
        &mut self,
        rules: &'a Resolved,
        kind: i32,
        context: GameplayContext,
        targets: &[Option<Target>; 8],
        readiness: [bool; 3],
    ) -> Option<(Target, &'a Sequence)> {
        let ready = context.gameplay
            && (automatic_start_allowed(context.status, context.situation, context.stopped, false) || airborne_ready(context));
        for &target in targets.iter().flatten() {
            let Some(index) = event(target.status) else { continue };
            let Some(recipe) = rules.events[index] else { continue };
            if !readiness[index] {
                self.feedback = Feedback::Readiness;
                continue;
            }
            if !ready || !valid_event(&target) || context.situation == situation::AIR && !recipe.airborne {
                continue;
            }
            let consumed = self.tracks.iter().flatten().any(|t| t.used && t.continues(&target));
            let retry = self.acquisition.is_some_and(|a| {
                a.preempted && !a.delivered && a.pending.is_none() && a.event.continues(&target)
            });
            if consumed && !retry {
                continue;
            }
            let sequence = rules.simple_sequence(index)?;
            if recipe.offensive {
                if let Some(reason) = Self::simple_rejection(kind, context, &target, sequence, recipe.start) {
                    self.feedback = reason;
                    continue;
                }
            } else {
                let dx = (target.position[0] - context.position[0]).abs();
                let dy = (target.position[1] - context.position[1]).abs();
                if !(dx.is_finite() && dx <= sequence.reaction.max && dy <= sequence.reaction.height) {
                    continue;
                }
            }
            return Some((target, sequence));
        }
        None
    }

    /// Samples an automatic simple reaction.
    pub fn sample_simple(
        &mut self,
        allowed: bool,
        rules: &Resolved,
        settings: AssistSettings,
        context: GameplayContext,
        targets: [Option<Target>; 8],
        follow: Option<Opponent>,
    ) -> ControllerOutput {
        self.sample_simple_ready(allowed, rules, settings, context, targets, follow, [context.can_act; 3])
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
        context: GameplayContext,
        targets: [Option<Target>; 8],
        follow: Option<Opponent>,
        readiness: [bool; 3],
    ) -> ControllerOutput {
        if follow.is_some_and(|enemy| {
            Some(enemy.id) == self.target
                && !automatic_follow_target_available(enemy.status)
                && (self.up_b.receipt_pending() || self.plan.as_ref().is_some_and(|plan| !plan.inputs_only()))
        }) {
            self.cancel();
            self.feedback = Feedback::MissingTarget;
            return ControllerOutput::default();
        }
        if !context.gameplay {
            self.cancel();
            self.tracks = [None; crate::shared::observations::battle_objects::FIGHTER_CAPACITY];
            return ControllerOutput::default();
        }
        // A live event can become usable after shieldstun or recovery.
        if !context.stopped {
            self.observe_simple_events(&targets);
        }
        let pending = self.acquisition.is_some_and(|a| a.pending.is_some());
        self.observe_acquisition(&targets);
        if !allowed {
            return self.cancel_output();
        }
        let mut release = ControllerOutput::NONE;
        if self.plan.is_some() {
            release = self.play_simple(settings, context, follow);
            if self.plan.is_some() || self.feedback != Feedback::Finished || pending {
                return release;
            }
        } else if self.acquisition.is_some_and(|a| a.pending.is_some()) {
            return ControllerOutput::NONE;
        } else {
            self.feedback = Feedback::Watching;
        }
        // A completed tape may hand off this observation once. The mapper
        // still inserts a release if the new response needs a held button.
        let Some(enemy) = self.admit_simple(rules, settings.fighter_kind, context, &targets, readiness) else {
            return release;
        };
        self.play_simple(settings, context, Some(enemy))
    }

    fn play_simple(&mut self, settings: AssistSettings, context: GameplayContext, follow: Option<Opponent>) -> ControllerOutput {
        let Some(plan) = self.plan.as_mut() else { return ControllerOutput::NONE };
        let locked = follow.filter(|enemy| Some(enemy.id) == self.target);
        let output = match sample_automatic_plan(plan, &mut self.up_b, settings, context, locked) {
            PlaybackStep::Output(output) => output,
            PlaybackStep::Waiting => return ControllerOutput::NONE,
            PlaybackStep::Cancelled => {
                self.cancel();
                return ControllerOutput::NONE;
            }
            PlaybackStep::MissingTarget => {
                self.cancel();
                self.feedback = Feedback::MissingTarget;
                return ControllerOutput::NONE;
            }
        };
        if plan.finished() {
            self.feedback = if plan.completion_reason() == Some("completed") {
                Feedback::Finished
            } else {
                Feedback::Cancelled
            };
            self.up_b.disarm();
            self.plan = None;
            self.target = None;
            self.acquisition = None;
        }
        output
    }

    fn simple_rejection(kind: i32, context: GameplayContext, t: &Target, sequence: &Sequence, start: SimpleStart) -> Option<Feedback> {
        use native_states::transition_terms::*;
        let enemy = t.opponent(t.situation, t.actionable_in);
        let contact = crate::policies::opening::Contact::reaction_recipe(
            sequence, kind, crate::fighters::fighter_data::standing_grab_startup(kind), context, enemy,
        );
        // A frozen pose can still have a known recovery window. Do not
        // extrapolate stale travel through that pose.
        if t.rate == 0. && t.velocity != [0.; 2] {
            Some(Feedback::UnknownTiming)
        } else if context.shield_threat {
            Some(Feedback::IncomingThreat)
        } else if contact.startup.is_none() {
            Some(Feedback::UnknownTiming)
        } else if !contact.opportunity(enemy, context.input_delay, 0., false).is_some_and(|mut opportunity| {
            opportunity.cancel_unless_current(enemy, context.gameplay);
            opportunity.within_known_opening()
        }) {
            Some(Feedback::Opening)
        } else if !contact.projected_range(&context, enemy, start.distance, start.height, context.input_delay) {
            Some(Feedback::Range)
        } else if context.situation == situation::GROUND && context.velocity[0] != 0.
            && matches!(start.ground_transition, Some(CONT_ATTACK_S4_START | CONT_ATTACK_HI4_START | CONT_ATTACK_LW4_START))
        {
            // A smash brakes the run. Require the target to be in reach even
            // without relying on continued running throughout startup.
            let mut planted = context;
            planted.velocity[0] = 0.;
            (!contact.projected_range(&planted, enemy, start.distance, start.height, context.input_delay))
                .then_some(Feedback::Range)
        } else { None }
    }

    /// Commit the first ready, unconsumed event.
    fn admit_simple(
        &mut self,
        rules: &Resolved,
        kind: i32,
        context: GameplayContext,
        targets: &[Option<Target>; 8],
        readiness: [bool; 3],
    ) -> Option<Opponent> {
        let (t, sequence) = self.simple_candidate(rules, kind, context, targets, readiness)?;
        let mut sequence = *sequence;
        if let Some(track) = self.tracks.iter_mut().flatten().find(|track| track.id == t.id) {
            track.used = true;
        }
        self.generation = self.generation.wrapping_add(1);
        self.acquisition = Some(Acquisition {
            generation: self.generation,
            event: Track { id: t.id, status: t.status, motion: t.motion, frame: t.frame, rate: t.rate, used: true },
            delivered: false,
            pending: None,
            preempted: false,
        });
        // Grounded is an admission condition, not a reason to release
        // ownership halfway through a special move.
        if starts_direct_up_b(&sequence) && context.situation == situation::GROUND {
            sequence.ground_only = false;
            self.up_b.arm(context, false);
        } else {
            self.up_b.disarm();
        }
        // These three event families have known native situations. Keep
        // first-frame conditional checks consistent with the subsequent
        // read-only follow sample.
        let situation = if matches!(t.status, native_states::ESCAPE_AIR | native_states::ESCAPE_AIR_SLIDE) {
            situation::AIR
        } else {
            situation::GROUND
        };
        let enemy = t.opponent(situation, None);
        self.target = Some(t.id);
        let mut plan = automatic_plan(sequence, enemy);
        if airborne_ready(context) {
            plan.allow_airborne_recovery();
        }
        self.plan = Some(plan);
        Some(enemy)
    }
}
