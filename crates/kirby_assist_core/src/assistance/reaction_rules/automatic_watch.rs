//! Small revision-built observation metadata; no per-poll tape copies/scans.
use crate::fighters::native_states::{self, situation, status};
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SimpleStart {
    pub distance: f32,
    pub height: f32,
    pub ground_transition: Option<i32>,
}

/// Classify the opener once. Admission checks whether its wait has elapsed.
pub(in crate::assistance) fn first_ground_transition(sequence: &Sequence) -> Option<i32> {
    use native_states::transition_terms::*;
    use crate::shared::native_input::{MAPPER_A, SEQUENCE_JUMP_BUTTONS};
    let mut actions = sequence.actions();
    // An already satisfied condition can lead straight to an attack in this
    // report. Timed movement and waits still use their own playback clock.
    while let [Action::Check { .. } | Action::Face(_) | Action::Range(_) | Action::Empty, tail @ ..] = actions {
        actions = tail;
    }
    let action = *actions.first()?;
    if is_up_special(action) { return Some(CONT_SPECIAL_HI); }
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
    /// Use the same effective delay as playback, without editing the saved tape.
    pub fn automatic_start_at(&self, event: AutomaticEvent, delay: u8) -> Option<SimpleStart> {
        let recipe = self.events[event.index()]?;
        let mut start = recipe.start;
        if crate::shared::timing::scheduled_start(recipe.start_delay, f32::from(delay)) != Some(0) {
            start.ground_transition = None;
        }
        Some(start)
    }

    pub fn automatic_needs_up_special(&self, enabled_events: u8) -> bool {
        self.needs_up_special_at(enabled_events, 0)
    }
    pub fn needs_up_special_at(&self, enabled_events: u8, delay: u8) -> bool {
        AutomaticEvent::ALL.into_iter().any(|event| enabled_events & (1 << event.index()) != 0
            && self.automatic_start_at(event, delay).is_some_and(|start|
                start.ground_transition == Some(native_states::transition_terms::CONT_SPECIAL_HI)))
    }
    pub fn simple_starts(&self) -> [Option<SimpleStart>; 3] {
        self.simple_starts_at(0)
    }
    pub fn simple_starts_at(&self, delay: u8) -> [Option<SimpleStart>; 3] {
        std::array::from_fn(|index| self.automatic_start_at(AutomaticEvent::ALL[index], delay))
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

fn simple_ready(context: GameplayContext) -> bool {
    context.gameplay && (automatic_start_allowed(context.status, context.situation, context.stopped, false)
        || airborne_ready(context))
}

fn in_range(context: GameplayContext, target: &Target, start: SimpleStart) -> bool {
    valid_event(target)
        && (target.position[0] - context.position[0]).abs() <= start.distance
        && (target.position[1] - context.position[1]).abs() <= start.height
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
    if !simple_ready(context)
        || !context.position.iter().all(|v| v.is_finite())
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
        if result[event] || !in_range(context, target, start) {
            continue;
        }
        use native_states::transition_terms::*;
        result[event] = match start.ground_transition {
            Some(CONT_SPECIAL_HI) => context.can_act,
            // The live collector checks the exact transition for direct cancels.
            // A legal up smash does not also need permission to grab or jump.
            Some(CONT_ATTACK_HI4_START | CONT_JUMP_SQUAT_BUTTON | CONT_CATCH) => true,
            _ if crate::assistance::out_of_shield::ground_grab_state(context.status) =>
                *shield.get_or_insert_with(&mut shield_ready),
            _ => true,
        };
    }
    result
}

/// No engine is created for an unconfigured fighter/event group. Existing
/// engines are borrowed in place instead of taken and rebuilt every poll.
#[expect(clippy::too_many_arguments, reason = "preserve the public automatic watch API used by host tests and adapters")]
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

fn is_up_special(action: Action) -> bool {
    use crate::shared::native_input::MAPPER_B;
    matches!(action.held_input(), Some((MAPPER_B, [0., 1.], [0., 0.], 1..)))
}

/// Receipt handling may skip only an actual, immediate first B press.
pub fn starts_direct_up_b(sequence: &Sequence) -> bool {
    immediate_up_b(sequence, 0.)
}

pub(in crate::assistance) fn immediate_up_b(sequence: &Sequence, delay: f32) -> bool {
    crate::shared::timing::scheduled_start(sequence.start_delay, delay) == Some(0)
        && sequence.actions().first().copied().is_some_and(is_up_special)
}

impl Engine {
    /// Keep roster order. A second actor cannot steal an already eligible event.
    fn simple_candidate<'a>(
        &mut self,
        rules: &'a Resolved,
        context: GameplayContext,
        targets: &[Option<Target>; 8],
        readiness: [bool; 3],
    ) -> Option<(Target, &'a Sequence)> {
        let ready = simple_ready(context);
        for &target in targets.iter().flatten() {
            let Some(index) = event(target.status) else { continue };
            let Some(recipe) = rules.events[index] else { continue };
            if !readiness[index] {
                self.feedback = Feedback::Readiness;
                continue;
            }
            if !ready || context.situation == situation::AIR && !recipe.airborne {
                continue;
            }
            let consumed = self.tracks.iter().flatten().any(|t| t.used && t.continues(&target));
            let retry = self.acquisition.is_some_and(|a| {
                a.preempted && !a.delivered && a.pending.is_none() && a.event.continues(&target)
            });
            if consumed && !retry {
                continue;
            }
            // The configured range is the trigger. Invincibility, recovery and
            // the selected move's startup do not delay a dodge response.
            if !in_range(context, &target, recipe.start) {
                self.feedback = Feedback::Range;
                continue;
            }
            if context.shield_threat {
                self.feedback = Feedback::IncomingThreat;
                continue;
            }
            return Some((target, rules.simple_sequence(index)?));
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

    /// Samples a simple reaction using the supplied native readiness snapshot.
    #[expect(clippy::too_many_arguments, reason = "preserve the public automatic watch API used by host tests and adapters")]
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
            self.finish(Feedback::MissingTarget);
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
            self.suspend();
            return ControllerOutput::NONE;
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
        let Some(enemy) = self.admit_simple(rules, context, &targets, readiness) else {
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
                self.finish(Feedback::MissingTarget);
                return ControllerOutput::NONE;
            }
        };
        if plan.finished() {
            let feedback = if plan.completion_reason() == Some("completed") {
                Feedback::Finished
            } else {
                Feedback::Cancelled
            };
            self.finish(feedback);
        }
        output
    }

    /// Commit the first ready, unconsumed event.
    fn admit_simple(
        &mut self,
        rules: &Resolved,
        context: GameplayContext,
        targets: &[Option<Target>; 8],
        readiness: [bool; 3],
    ) -> Option<Opponent> {
        let (t, sequence) = self.simple_candidate(rules, context, targets, readiness)?;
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
        if immediate_up_b(&sequence, context.sequence_input_delay) && context.situation == situation::GROUND {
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
