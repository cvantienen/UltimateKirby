//! Ordered file inputs: one cursor, one native-progress clock, no move lookup.
//! Simple inputs never query action readiness, hitboxes, or acceptance. Only
//! explicitly spatial steps use already-copied opponent/ground observations.
use super::{
    NativeAttempt, finite2, AssistSettings, ControllerOutput, GameplayContext, Opponent,
    SEQUENCE_BUTTONS,
};
use crate::fighters::native_states::situation;
use crate::fighters::native_states::GUARD;
use crate::fighters::native_states::GUARD_DAMAGE;
use crate::fighters::native_states::GUARD_OFF;
use crate::fighters::native_states::GUARD_ON;
use crate::sequence_config::{
    Action, Condition, Direction, InputReference, RangeCheck, Sequence, MAX_ACTIONS,
};
use crate::shared::native_input::MAPPER_A;
use crate::shared::native_input::MAPPER_B;
use crate::shared::native_input::SEQUENCE_GRAB_BUTTONS;
use crate::shared::native_input::MAPPER_RIGHT_STICK_DOWN;
use crate::shared::native_input::MAPPER_RIGHT_STICK_LEFT;
use crate::shared::native_input::MAPPER_RIGHT_STICK_RIGHT;
use crate::shared::native_input::MAPPER_RIGHT_STICK_UP;
use crate::shared::native_input::MAPPER_ZR;
use crate::shared::native_input::SEQUENCE_GUARD_BUTTONS;
use crate::shared::native_input::SEQUENCE_GUARD_INPUTS;
use crate::shared::native_input::SEQUENCE_JUMP_BUTTONS;

/// Plays one saved sequence as an ordered controller-input tape.
///
/// A tape is a list of steps plus a cursor (the index of the current step).
/// `sample` advances from copied native animation progress, not the number of
/// controller polls. Ordinary button steps are literal: they do not prove a
/// move started. Explicit spatial/predicate steps may inspect supplied facts.
/// Ground-action guards and late Up-B receipts are opt-in automatic-response
/// behavior; they are not hidden timing added to every saved ledge sequence.
pub struct Timeline {
    sequence: Sequence,
    cursor: u8,
    clock: NativeAttempt,
    step_start: f32,
    timing_initialized: bool,
    entered: bool,
    direction: f32,
    cstick_direction: f32,
    origin: f32,
    enemy: Opponent,
    done: bool,
    completion_reason: Option<&'static str>,
    /// controller input output.
    output: ControllerOutput,
    spatial_steps: u32,
    ground_steps: u32,
    right_stick: [f32; 2],
    blocked: bool,
    ledge_facing: Option<bool>,
    facing_captured: bool,
    manual_epoch: u64,
    shield_handoff: bool,
    continuous_progress: bool,
    up_b_confirmed: bool,
    airborne_recovery: bool,
    grounded_automatic_actions: bool,
    automatic_ground_steps: u32,
    facing_jumps: [u8; MAX_ACTIONS],
}

/// One observation shared by every step handler of a sample.
#[derive(Clone, Copy)]
struct Frame {
    ctx: GameplayContext,
    /// Last known state of the tracked opponent.
    enemy: Opponent,
    /// The tracked opponent as observed on this very poll, if usable.
    fresh: Option<Opponent>,
    anchor: Option<[f32; 2]>,
    inward: f32,
    grab_reach: f32,
    /// Native frames since the tape started (rebased by each `while_held` loop).
    now: f32,
    /// Native frames the current action has been running.
    elapsed: f32,
}
pub(crate) fn satisfied_setup(action: Action, ctx: GameplayContext, enemy: Opponent) -> bool {
    match action {
        Action::Face(d) => helpers::facing_satisfied(ctx, helpers::direction(d, ctx, enemy, None, 0.)),
        Action::Check { condition, value, .. } => helpers::condition_met(condition, ctx, Some(enemy), value),
        Action::Chase { gap, .. } | Action::Approach { gap, .. } =>
            (enemy.position[0] - ctx.position[0]).abs() <= gap,
        Action::Walk { direction, units, min_gap, .. } => {
            let dir = helpers::direction(direction, ctx, enemy, None, 0.);
            dir == 0. || units <= 0.
                || min_gap.is_some_and(|gap| (enemy.position[0] - ctx.position[0]) * dir <= gap)
        }
        _ => false,
    }
}

impl Frame {
    fn grounded(&self) -> bool {
        self.ctx.situation == situation::GROUND
    }
    fn enemy_dx(&self) -> f32 {
        self.enemy.position[0] - self.ctx.position[0]
    }
    fn safe_ground(&self, toward_positive: bool) -> bool {
        self.ctx.safe_ground[usize::from(toward_positive)]
    }
    fn direction(&self, d: Direction) -> f32 {
        direction(d, self.ctx, self.enemy, self.anchor, self.inward)
    }
}

/// What one action asks of the transition loop.
enum Step {
    /// Satisfied: begin the next action at this native time, in this sample.
    Advance(
        /// Carries the amount of motion progress to advance in `Step`.
        f32,
    ),
    /// Branch to a compiled destination at the current time.
    Goto(
        /// Carries the target step index in `Step`.
        u8,
    ),
    /// `Output` option in the `Step` Smash policy state.
    Output(
        /// Carries the controller output to send in `Step`.
        ControllerOutput,
    ),
    /// `End` option in the `Step` Smash policy state.
    End(
        /// Carries the end marker label in `Step`.
        &'static str,
    ),
    /// End the tape and hand this very sample back to physical input.
    Release(
        /// Carries the release marker label in `Step`.
        &'static str,
    ),
}

impl Timeline {
    /// Only automatic tapes reject a pending Grab/Up-B after manual takeoff.
    /// Classify once at acquisition; the per-observation test is a bit mask.
    pub fn guard_automatic_ground_actions(&mut self) {
        self.grounded_automatic_actions = true;
        self.automatic_ground_steps = step_mask(self.sequence.actions(), |a| {
            literal(*a).is_some_and(|l| {
                l.buttons & SEQUENCE_GRAB_BUTTONS != 0 || l.buttons & MAPPER_B != 0 && l.stick[1] > 0.5
            })
        });
    }
    /// Only a fresh airborne-compatible reaction may buffer through damage recovery.
    pub fn allow_airborne_recovery(&mut self) {
        self.airborne_recovery = true;
        self.grounded_automatic_actions = false;
        self.automatic_ground_steps = 0;
    }
    /// Ledge responses can finish a delivered hold after a short gap.
    /// Start the next input on this poll with its full frame budget.
    pub fn allow_continuous_progress(&mut self) {
        self.continuous_progress = true;
    }
    /// A late native receipt resumes AFTER the already delivered initial B.
    /// Keep the total timeout clock and grant the next authored step its full budget.
    pub fn confirm_initial_up_b(&mut self, ctx: GameplayContext, enemy: Opponent) {
        self.clock
            .advance_pause(ctx, Some(enemy), self.sequence.timeout);
        self.goto(1, self.clock.elapsed());
        self.up_b_confirmed = true;
        self.timing_initialized = true;
        self.done = false;
        self.output = ControllerOutput::default();
        self.right_stick = [0.; 2];
    }
    /// Constructs a new value with the type’s initial state.
    pub fn new(sequence: Sequence, enemy: Opponent) -> Self {
        let actions = sequence.actions();
        Self {
            sequence,
            cursor: 0,
            clock: NativeAttempt::default(),
            step_start: f32::from(sequence.start_delay),
            timing_initialized: false,
            right_stick: [0.0; 2],
            blocked: false,
            ledge_facing: None,
            facing_captured: false,
            manual_epoch: 0,
            shield_handoff: false,
            continuous_progress: false,
            up_b_confirmed: false,
            airborne_recovery: false,
            grounded_automatic_actions: false,
            automatic_ground_steps: 0,
            facing_jumps: facing_jumps(actions),
            spatial_steps: step_mask(actions, is_spatial),
            ground_steps: step_mask(actions, moves_on_ground),
            entered: false,
            direction: 0.0,
            cstick_direction: 1.0,
            origin: 0.0,
            enemy,
            done: crate::sequence_config::validate_facing_blocks(actions).is_err(),
            completion_reason: None,
            output: ControllerOutput::default(),
        }
    }
    /// Determines whether ground.
    pub fn needs_ground(&self) -> bool {
        steps_remain(self.ground_steps, self.cursor)
    }
    pub fn finished(&self) -> bool {
        self.done
    }
    pub fn walking(&self) -> bool {
        !self.done
            && matches!(
                self.current(),
                Some(
                    Action::Walk { .. }
                        | Action::Approach {
                            airborne: false,
                            ..
                        }
                )
            )
    }
    /// Optional analog-only tail, eligible for explicit manual handback by the
    /// automatic reaction owner. Literal ledge/button playback stays unchanged.
    pub fn drifting(&self) -> bool {
        !self.done
            && self.entered
            && self.output.requested == 0
            && matches!(self.current(), Some(Action::Drift { .. }))
    }
    /// A literal neutral A hold, while this timeline still requests that input.
    pub fn attack_hold(&self) -> bool {
        !self.done
            && self.entered
            && self.output.requested & MAPPER_A != 0
            && self.current().and_then(literal).is_some_and(|l| {
                l.buttons == MAPPER_A && l.stick == [0.; 2] && l.cstick == [0.; 2] && l.hold > 1
            })
    }
    pub fn right_stick(&self) -> [f32; 2] {
        self.right_stick
    }
    pub fn inputs_only(&self) -> bool {
        !steps_remain(self.spatial_steps, self.cursor)
    }
    fn current(&self) -> Option<Action> {
        self.sequence
            .actions()
            .get(usize::from(self.cursor))
            .copied()
    }
    /// Completes the active operation and records its final state.
    pub(super) fn step_number(&self) -> u8 {
        self.cursor.saturating_add(1).min(self.sequence.len)
    }
    pub fn completion_reason(&self) -> Option<&'static str> {
        self.completion_reason
    }
    fn finish(&mut self, reason: &'static str) -> ControllerOutput {
        self.done = true;
        self.completion_reason = Some(reason);
        self.right_stick = [0.0; 2];
        self.output = neutral();
        self.output
    }
    /// End the tape and return control now, rather than blanking one more
    /// packet of buffered human inputs.
    fn release(&mut self, reason: &'static str) -> ControllerOutput {
        self.finish(reason);
        self.output = ControllerOutput::default();
        self.output
    }
    fn goto(&mut self, cursor: u8, start: f32) {
        self.cursor = cursor;
        self.step_start = start;
        self.entered = false;
        self.blocked = false;
    }
    fn next(&mut self, start: f32) {
        self.goto(self.cursor + 1, start);
    }
    /// Updates the toggle state from the current button sample and match state.
    #[inline(always)]
    pub fn sample(
        &mut self,
        settings: AssistSettings,
        ctx: GameplayContext,
        enemy: Option<Opponent>,
        anchor: Option<[f32; 2]>,
        inward: f32,
    ) -> ControllerOutput {
        if self.done {
            return self.output;
        }
        // A manual jump/takeoff must not leave an automatic Grab/Up-B queued.
        // Authored aerial attacks without Grab/Up-B stay literal.
        let takeoff = self.grounded_automatic_actions
            && (ctx.situation != situation::GROUND
                || ctx.status == crate::fighters::native_states::status::JUMP_SQUAT);
        let up_b = takeoff
            && crate::fighters::native_states::up_special_status(settings.fighter_kind, ctx.status);
        if takeoff && !up_b && steps_remain(self.automatic_ground_steps, self.cursor) {
            // Cancel before a preceding wait/neutral step can keep masking the manual jump.
            return self.release("automatic_ground_action_became_airborne");
        }
        let out = self.sample_inner(settings, ctx, enemy, anchor, inward);
        if takeoff {
            let grab = out.requested & SEQUENCE_GRAB_BUTTONS != 0;
            let special =
                out.requested & MAPPER_B != 0 && out.stick.is_some_and(|s| s[1] > 0.5) && !up_b;
            if grab || special {
                return self.release("automatic_ground_action_became_airborne");
            }
        }

        // Keep guard through direct native shield cancels, rather than release shield
        // in the same packet. Apply this only to the returned output: cached
        // literal controls must not retain an injected guard after a status
        // change/takeoff on a duplicate clock sample. No retry or extra frame.
        if ctx.situation == situation::GROUND {
            crate::policies::out_of_shield::direct_shield_input(
                shield_input_status(ctx),
                out,
                self.right_stick,
            )
        } else {
            out
        }
    }
    /// Samples the inner.
    fn sample_inner(
        &mut self,
        settings: AssistSettings,
        ctx: GameplayContext,
        enemy: Option<Opponent>,
        anchor: Option<[f32; 2]>,
        inward: f32,
    ) -> ControllerOutput {
        if let Some(out) = self.gate(settings.fighter_kind, ctx) {
            return out;
        }
        let fresh = enemy.filter(|e| e.id == self.enemy.id && finite2(e.position));
        if fresh.is_none() && self.current().is_some_and(|a| needs_opponent(a, anchor)) {
            return self.release("opponent_target_unavailable");
        }
        if !self.timing_initialized {
            if !ctx.sequence_input_delay.is_finite()
                || !(0.0..=120.0).contains(&ctx.sequence_input_delay)
            {
                return self.finish("invalid_input_delay");
            }
            // Shift acquisition only. Every emitted hold/release keeps its full
            // duration, including when the queue exceeds the configured delay.
            self.sequence.start_delay = self
                .sequence
                .start_delay
                .saturating_sub(ctx.sequence_input_delay as u16);
            self.step_start = f32::from(self.sequence.start_delay);
            self.timing_initialized = true;
        }
        if !self.facing_captured {
            self.ledge_facing = facing_saved_ledge(ctx, anchor);
            self.facing_captured = true;
        }
        let before = self.clock.elapsed();
        self.clock.advance_pause(
            ctx,
            enemy.filter(|e| e.id == self.enemy.id),
            self.sequence.timeout,
        );
        let now = self.clock.elapsed();
        if let Some(reason) = self.clock_fault(before, now) {
            return self.finish(reason);
        }
        if ctx.stopped {
            return self.stopped_output(ctx, now);
        }
        // The first observation is frame zero. Later duplicate polls reuse the
        // output even if the mapper tick or opponent metadata changes.
        if self.entered
            && !self.shield_handoff
            && now == before
            && !self.current().is_some_and(is_predicate)
        {
            return self.output;
        }
        if !self.shield_handoff || !self.entered {
            self.right_stick = [0.0; 2];
        }
        if let Some(enemy) = fresh {
            self.enemy = enemy;
        }
        if now < f32::from(self.sequence.start_delay) {
            return self.hold_neutral();
        }
        let frame = Frame {
            ctx,
            enemy: self.enemy,
            fresh,
            anchor,
            inward,
            grab_reach: settings.fighter.grab.standing_range,
            now,
            elapsed: 0.0,
        };
        self.advance(frame)
    }
    /// Scope and ownership checks that end the tape (or keep an until-manual
    /// hold) before this observation advances the clock.
    fn gate(&mut self, fighter_kind: i32, ctx: GameplayContext) -> Option<ControllerOutput> {
        // Death, ordinary capture and hitstun end this visit. Attack recovery,
        // jump squat, air states, shield and special phases do not gate inputs.
        if crate::shared::controller::action_owner::native_grab_active(ctx.status) {
            return Some(self.release("native_grab_handoff"));
        }
        // Damage/capture already ended this tape. Return control now.
        self.airborne_recovery &= ctx.can_air_attack
            && crate::fighters::native_states::airborne_damage_input(
                ctx.status, ctx.situation, ctx.reaction_remaining,
            );
        if crate::fighters::native_states::fighter_sequence_interrupted(fighter_kind, ctx.status)
            && !self.airborne_recovery
        {
            return Some(self.release("scope_end_or_damage"));
        }
        if !ctx.gameplay || !ctx.held {
            return Some(self.release("scope_end_or_damage"));
        }
        // Ordinary physical input is masked throughout the tape, not treated
        // as cancellation. Only explicit until-manual holds hand back on intent.
        if self.sequence.ground_only && ctx.situation != situation::GROUND {
            return Some(self.release("ground_only_airborne"));
        }
        // This explicit hold has no elapsed-frame deadline once entered. It
        // never injects an airborne dodge and fresh physical input ends the tape.
        if self.entered
            && matches!(
                self.current(),
                Some(Action::ShieldUntilManual | Action::Input { frames: 0, .. })
            )
        {
            let shield = matches!(self.current(), Some(Action::ShieldUntilManual))
                || self.output.requested & MAPPER_ZR != 0;
            if shield && ctx.situation != situation::GROUND
                || ctx.manual_input_epoch != self.manual_epoch
            {
                // Physical input owns this very sample.
                return Some(self.release("manual_takeover_or_airborne"));
            }
            return Some(self.output);
        }
        None
    }
    /// End the tape when the native clock is invalid, timed out, or jumped by
    /// more than one observation can account for.
    fn clock_fault(&mut self, before: f32, now: f32) -> Option<&'static str> {
        if self.clock.expired {
            return Some("clock_invalid_or_timeout");
        }
        (now - before > 1.25 && !self.gap_tolerated(before, now)).then_some("native_clock_gap")
    }
    /// Whether the current step can absorb a native-clock jump of more than one
    /// frame between observations.
    fn gap_tolerated(&mut self, before: f32, now: f32) -> bool {
        let stable_rate = self.clock.stable_rate();
        // No scheduled edge was missed while waiting for the first input.
        // Landing exactly on its deadline must emit it on this poll.
        let start = f32::from(self.sequence.start_delay);
        if stable_rate && before < start && now <= start {
            return true;
        }
        let current = self.current();
        let hold_end = |frames: u8, start: f32| start + f32::from(frames);
        // Constant reports, including neutral waits, have no internal edges.
        // A strict tape must still abort if the next edge is already past.
        let inside_hold = stable_rate && self.entered
            && matches!(
                current,
                Some(Action::Input { frames, .. } | Action::OpponentInput { frames, .. }
                    | Action::Controller { frames, .. } | Action::Wait(frames))
                    if now <= hold_end(frames, self.step_start)
            );
        // Native startup ended the B press. A gap wholly inside the
        // following drift has no button boundary to replay or reschedule.
        let inside_confirmed_drift = self.up_b_confirmed && stable_rate && self.entered
            && matches!(current, Some(Action::Drift { frames, .. })
                if now <= hold_end(frames, self.step_start));
        let inside_continuous = self.continuous_progress
            && self.entered
            && matches!(
                current,
                Some(Action::Drift { frames, .. } | Action::Wait(frames))
                    if now < hold_end(frames, self.step_start)
            );
        let resume_boundary = self.continuous_progress
            && self.entered
            && !self.clock.expired
            && match current {
                Some(
                    Action::Input { frames, .. }
                    | Action::OpponentInput { frames, .. }
                    | Action::Controller { frames, .. }
                    | Action::Drift { frames, .. }
                    | Action::Wait(frames),
                ) if frames > 0
                    && before < hold_end(frames, self.step_start)
                    && now >= hold_end(frames, self.step_start) =>
                {
                    // The previous hold was already delivered. End it on this
                    // observation, rather than spending/skipping the next tap.
                    self.step_start = now - f32::from(frames);
                    true
                }
                _ => false,
            };
        // Shield-release recovery does not spend the pending action's duration.
        // A gap here cannot skip an input boundary; all sequence consumers must
        // preserve the handoff until the native shield-drop state ends.
        let waiting_handoff = self.shield_handoff;
        // Waiting predicates have no scheduled input boundary to miss. Evaluate
        // current native facts after a short gap; a successful check starts the
        // next action NOW, with its entire configured duration intact.
        let waiting_predicate = self.entered && current.is_some_and(is_waiting_predicate);
        inside_hold || inside_confirmed_drift || inside_continuous
            || resume_boundary || waiting_handoff || waiting_predicate
    }
    // A hit confirmed by the deadline stays valid through hitstop and shield stun.
    fn observe_block(&mut self, status: i32, elapsed: f32, limit: u8) {
        self.blocked |= status == GUARD_DAMAGE && elapsed <= f32::from(limit);
    }

    fn stopped_output(&mut self, ctx: GameplayContext, now: f32) -> ControllerOutput {
        if self.shield_handoff && matches!(ctx.status, GUARD_ON | GUARD | GUARD_DAMAGE) {
            self.entered = false;
            self.right_stick = [0.; 2];
            return self.hold_neutral();
        }
        if let Some(Action::ShieldUntilBlock(limit)) = self.current() {
            if now >= self.step_start {
                if ctx.situation != situation::GROUND {
                    return self.release("shield_requires_ground");
                }
                self.observe_block(ctx.status, now - self.step_start, limit);
                self.output = guard_hold();
            }
        }
        self.output
    }
    fn hold_neutral(&mut self) -> ControllerOutput {
        self.output = neutral();
        self.output
    }
    /// A held sequence can finish one pass and enter the next on this sample.
    /// Allow both passes of immediate checks and one rewind between them.
    fn advance(&mut self, mut f: Frame) -> ControllerOutput {
        let mut rewound = false;
        for _ in 0..=2 * MAX_ACTIONS {
            let Some(action) = self.current() else {
                if !rewound && self.rewind_loop(&mut f) {
                    rewound = true;
                    if f.now < self.step_start {
                        return self.hold_neutral();
                    }
                    continue;
                }
                return self.finish("completed");
            };
            if f.fresh.is_none() && needs_opponent(action, f.anchor) {
                return self.release("opponent_target_unavailable");
            }
            if let Some(reason) = self.invalid_step(action, &f) {
                return self.finish(reason);
            }
            let handoff =
                shield_handoff_needed(action, shield_input_status(f.ctx), f.ctx.situation);
            if self.shield_handoff && self.entered {
                if handoff {
                    if f.ctx.status == GUARD_OFF && buffers_after_shield_release(action) {
                        return self.output;
                    }
                    self.right_stick = [0.; 2];
                    self.entered = false;
                    return self.hold_neutral();
                }
                self.shield_handoff = false;
                self.step_start = f.now;
            }
            if !self.entered {
                // Satisfied spatial checks do not perform an input. Resolve them
                // before shield handoff so a no-op cannot pay shield-drop recovery.
                // (A near Chase branch must preserve direct Up-B out of shield.)
                if satisfied_on_entry(action, &f) {
                    self.next(f.now);
                    continue;
                }
                // Release shield neutrally first, then buffer attacks during
                // guard-off without spending their authored action duration.
                let buffer =
                    handoff && f.ctx.status == GUARD_OFF && buffers_after_shield_release(action);
                if handoff {
                    self.shield_handoff = true;
                    if !buffer {
                        return self.hold_neutral();
                    }
                    self.step_start = f.now;
                } else if self.shield_handoff {
                    self.shield_handoff = false;
                    self.step_start = f.now;
                }
                if let Some(reason) = self.enter(action, &f) {
                    return self.finish(reason);
                }
            }
            f.elapsed = f.now - self.step_start;
            match self.run_step(action, &f) {
                Step::Advance(start) => self.next(start),
                Step::Goto(cursor) => self.goto(cursor, f.now),
                Step::Output(out) => {
                    self.output = out;
                    return out;
                }
                Step::End(reason) => return self.finish(reason),
                Step::Release(reason) => return self.release(reason),
            }
        }
        self.finish("transition_limit")
    }
    /// A `while_held` tape repeats after its last action: rebase the native
    /// clock to the loop start so no extra frame is spent between repetitions.
    fn rewind_loop(&mut self, f: &mut Frame) -> bool {
        if !(self.sequence.while_held
            && self.step_start > 0.0
            && !self.sequence.actions().is_empty())
        {
            return false;
        }
        let duration = self.step_start;
        self.clock.consume(duration);
        f.now -= duration;
        self.step_start = f32::from(self.sequence.start_delay);
        self.cursor = 0;
        self.ledge_facing = facing_saved_ledge(f.ctx, f.anchor);
        self.entered = false;
        true
    }
}

#[path = "file_timeline/actions.rs"]
mod actions;
#[path = "file_timeline/helpers.rs"]
mod helpers;
use helpers::*;

#[cfg(test)]
#[path = "../../../../tests/unit/ledge_trap_file_timeline.rs"]
mod tests;
