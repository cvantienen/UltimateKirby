//! Ordered action execution against copied frame observations.
use super::*;

impl Timeline {
    /// Parameter and geometry preconditions of an action about to run.
    pub(super) fn invalid_step(&self, action: Action, f: &Frame) -> Option<&'static str> {
        if let Action::LedgePosition { offset, strength, tolerance, brake, frames } = action {
            if !f.grounded() {
                return Some("ledge_position_requires_ground");
            }
            if !self.entered
                && (!(0. ..=200.).contains(&offset)
                    || !(0.3..=1.).contains(&strength)
                    || !(0. ..=20.).contains(&tolerance)
                    || !(0. ..=100.).contains(&brake)
                    || !(1..=3600).contains(&frames))
            {
                return Some("invalid_ledge_position");
            }
        }
        (needs_saved_ledge(action) && !f.anchor.is_some_and(finite2)).then_some("saved_ledge_unavailable")
    }
    /// Capture per-action references once, at the observation that starts it.
    pub(super) fn enter(&mut self, action: Action, f: &Frame) -> Option<&'static str> {
        self.entered = true;
        self.manual_epoch = f.ctx.manual_input_epoch;
        self.origin = f.ctx.position[0];
        if let Action::LedgePosition { offset, .. } = action {
            let Some(goal) = ledge_goal(f.ctx, f.anchor, f.inward, offset) else {
                return Some("ledge_position_unavailable");
            };
            self.origin = goal;
        }
        self.direction = match action {
            Action::Controller { reference, cstick_reference, .. } => {
                let axis = |r| match r {
                    InputReference::Screen => 1.,
                    InputReference::Facing => f.ctx.facing.signum(),
                    InputReference::Opponent => f.direction(Direction::Opponent),
                };
                self.cstick_direction = axis(cstick_reference);
                axis(reference)
            }
            Action::OpponentInput { .. } => f.direction(Direction::Opponent),
            Action::Input { relative: true, .. } | Action::Tap { .. } => f.ctx.facing.signum(),
            // Grounded backward stick can turn the fighter around.
            // Keep this action's initial direction rather than chasing
            // that turnaround and alternating left/right each update.
            Action::Drift {
                direction: Direction::Backward,
                ..
            } => -f.ctx.facing.signum(),
            Action::Face(d)
            | Action::Walk { direction: d, .. }
            | Action::Run { direction: d, .. } => f.direction(d),
            _ => 0.0,
        };
        None
    }
    /// Runs the step.
    pub(super) fn run_step(&mut self, action: Action, f: &Frame) -> Step {
        match action {
            Action::Empty | Action::EndFacing => Step::Advance(f.now),
            Action::ElseFacing => self
                .facing_jump()
                .map_or(Step::End("invalid_facing_block"), Step::Goto),
            Action::IfFacingLedge { away } => self.branch(
                away,
                self.ledge_facing,
                "saved_ledge_facing_unavailable",
                f.now,
            ),
            Action::IfFacingOpponent { away } => self.branch(
                away,
                self.opponent_facing(f, away, usize::from(self.cursor)),
                "facing_opponent_unavailable",
                f.now,
            ),
            Action::Check { condition, value, wait } => {
                if (wait == 0 || f.elapsed <= f32::from(wait))
                    && condition_met(condition, f.ctx, f.fresh, value)
                {
                    Step::Advance(f.now)
                } else if f.elapsed >= f32::from(wait) {
                    Step::End("condition_failed_or_timeout")
                } else {
                    Step::Output(neutral())
                }
            }
            Action::ShieldUntilManual | Action::ShieldUntilBlock(_) if !f.grounded() => {
                Step::Release("shield_requires_ground")
            }
            Action::ShieldUntilManual => Step::Output(guard_hold()),
            Action::ShieldUntilBlock(frames) => {
                self.observe_block(f.ctx.status, f.elapsed, frames);
                if self.blocked && !f.ctx.shield_threat && shield_input_status(f.ctx) != GUARD_DAMAGE {
                    if !f.ctx.can_grab && self.block_leads_to_grab(f) {
                        if !shielding(f.ctx.status) || f.elapsed >= f32::from(frames) {
                            return Step::Release("shield_grab_unavailable");
                        }
                        return Step::Output(guard_hold());
                    }
                    Step::Advance(f.now)
                } else if !self.blocked && f.elapsed >= f32::from(frames) {
                    Step::End("shield_wait_timeout")
                } else {
                    Step::Output(guard_hold())
                }
            }
            Action::Input { buttons, stick, frames, relative } => {
                self.step_input(buttons, stick, frames, relative, f)
            }
            Action::OpponentInput { buttons, stick, frames } => {
                if f.fresh.is_none() || frames == 0 {
                    return Step::End("opponent_input_target_unavailable");
                }
                self.step_input(buttons, stick, frames, true, f)
            }
            Action::Tap { buttons, stick, hold, gap, frames } => {
                if let Some(end) = self.hold_ended(f, frames) {
                    return end;
                }
                let period = (u16::from(hold) + u16::from(gap)).max(1);
                if f.elapsed.floor() as u16 % period < u16::from(hold) {
                    self.press(buttons, stick, hold, true)
                } else {
                    Step::Output(neutral())
                }
            }
            Action::Controller {
                buttons,
                stick,
                mut cstick,
                frames,
                reference,
                cstick_reference,
            } => {
                let opponent_relative = |r| matches!(r, InputReference::Opponent);
                if (opponent_relative(reference) || opponent_relative(cstick_reference)) && f.fresh.is_none()
                {
                    return Step::End("controller_target_unavailable");
                }
                if frames == 0 {
                    return Step::End("invalid_controller_duration");
                }
                if let Some(end) = self.hold_ended(f, frames) {
                    return end;
                }
                cstick[0] *= self.cstick_direction;
                self.right_stick = cstick;
                self.press(buttons | cstick_buttons(cstick), stick, frames, true)
            }
            Action::CStick { stick, frames } => {
                if let Some(end) = self.hold_ended(f, frames) {
                    return end;
                }
                self.right_stick = stick;
                Step::Output(controls([0.0; 2], cstick_buttons(stick)))
            }
            Action::Wait(frames) => self.hold_ended(f, frames).unwrap_or(Step::Output(neutral())),
            Action::Drift { direction: d, strength, frames } => {
                if let Some(end) = self.hold_ended(f, frames) {
                    return end;
                }
                let dir = if d == Direction::Backward { self.direction } else { f.direction(d) };
                Step::Output(controls([dir * strength, 0.0], 0))
            }
            Action::Face(d) => self.step_face(d, f),
            Action::Walk { units, strength, min_gap, .. } => self.step_walk(units, strength, min_gap, f),
            Action::Run { units, .. } => self.step_run(units, f),
            Action::LedgePosition {
                strength,
                tolerance,
                brake,
                frames,
                ..
            } => self.step_ledge_position(strength, tolerance, brake, frames, f),
            Action::Chase {
                strength,
                frames,
                gap,
            } => self.step_chase(strength, frames, gap, f),
            Action::Approach {
                airborne,
                strength,
                frames,
                gap,
            } => Self::step_approach(airborne, strength, frames, gap, f),
            Action::Range(range) => self.step_range(range, f),
        }
    }
    fn step_run(&self, units: f32, f: &Frame) -> Step {
        if self.direction == 0.0 || (f.ctx.position[0] - self.origin) * self.direction >= units {
            Step::Advance(f.now)
        } else if self.walk_blocked(f) {
            Step::End("walk_timeout")
        } else {
            Step::Output(controls([self.direction, 0.0], 0))
        }
    }
    fn step_chase(&self, strength: f32, frames: u8, gap: f32, f: &Frame) -> Step {
        let dx = f.enemy_dx();
        if dx.abs() <= gap {
            return Step::Advance(f.now);
        }
        if let Some(end) = self.hold_ended(f, frames) {
            return end;
        }
        if !f.grounded() || !f.safe_ground(dx > 0.) {
            return Step::End("unsafe_chase");
        }
        Step::Output(controls([dx.signum() * strength, 0.], 0))
    }
    fn step_approach(airborne: bool, strength: f32, frames: u8, gap: f32, f: &Frame) -> Step {
        let dx = f.enemy_dx();
        if dx.abs() <= gap || f.elapsed >= f32::from(frames) {
            return Step::Advance(f.now);
        }
        // A file may place an air approach immediately after Jump;
        // wait through squat, spending the explicitly configured time.
        if airborne && f.ctx.situation != situation::AIR {
            return Step::Output(neutral());
        }
        if !airborne && (!f.grounded() || !f.safe_ground(dx > 0.0)) {
            return Step::End("unsafe_approach");
        }
        Step::Output(controls([dx.signum() * strength, 0.0], 0))
    }
    /// End of a plain timed hold: the next action starts exactly on the
    /// boundary, not at the (possibly later) observation.
    fn hold_ended(&self, f: &Frame, frames: impl Into<f32>) -> Option<Step> {
        let frames = frames.into();
        (f.elapsed >= frames).then_some(Step::Advance(self.step_start + frames))
    }
    fn facing_jump(&self) -> Option<u8> {
        Some(self.facing_jumps[usize::from(self.cursor)]).filter(|jump| *jump != u8::MAX)
    }
    // Keep the cursor on ShieldUntilBlock while a direct grab is locked.
    // Re-evaluate the live facing branch each time in case the attacker
    // crosses through guard. A rear jump attack needs no catch permission.
    fn block_leads_to_grab(&self, f: &Frame) -> bool {
        let next = usize::from(self.cursor) + 1;
        let actions = self.sequence.actions();
        match actions.get(next) {
            Some(Action::IfFacingOpponent { away }) => {
                actions.get(next + 1).is_some_and(|a| a.requests_grab())
                    && self.opponent_facing(f, *away, next) == Some(!*away)
            }
            Some(action) => action.requests_grab(),
            None => false,
        }
    }
    fn opponent_facing(&self, f: &Frame, away: bool, i: usize) -> Option<bool> {
        let enemy = f.fresh?;
        let facing = facing_toward(f.ctx, enemy.position[0])?;
        // A getup attack can slide through shield after shieldstun ends.
        // Only the immediate front grab after a block needs to stay in
        // front through startup. Other branches test the current pose.
        let actions = self.sequence.actions();
        if away || !facing || i == 0 || !matches!(actions[i - 1], Action::ShieldUntilBlock(_))
            || !actions.get(i + 1).is_some_and(|a| a.requests_grab())
            || enemy.status != crate::fighters::native_states::status::CLIFF_ATTACK
            || enemy.velocity[0] * f.ctx.facing >= 0.
        {
            return Some(facing);
        }
        let time = f.grab_startup? + f.ctx.input_delay;
        let [x, _] = crate::shared::observations::trajectory::Motion::contact_offset(&f.ctx, &enemy, time)?;
        facing_toward(f.ctx, f.ctx.position[0] + x)
    }
    fn branch(&self, away: bool, toward: Option<bool>, missing: &'static str, now: f32) -> Step {
        let Some(jump) = self.facing_jump() else {
            return Step::End("invalid_facing_block");
        };
        match toward {
            None => Step::End(missing),
            Some(toward) if toward != away => Step::Advance(now),
            Some(_) => Step::Goto(jump),
        }
    }
    fn step_input(&self, buttons: u32, stick: [f32; 2], frames: u8, relative: bool, f: &Frame) -> Step {
        if frames == 0 {
            if buttons == 0 || buttons & MAPPER_ZR != 0 && !f.grounded() {
                return Step::Release("invalid_manual_hold_scope");
            }
        } else if let Some(end) = self.hold_ended(f, frames) {
            return end;
        }
        self.press(buttons, stick, frames, relative)
    }
    fn press(&self, buttons: u32, mut stick: [f32; 2], frames: u8, relative: bool) -> Step {
        if relative {
            stick[0] *= self.direction;
        }
        let mut output = controls(stick, buttons);
        // A one-frame recipe jump is an intentional short hop. Preserve that
        // decision until the native mapper handles the cached output instead
        // of relying on the mapper observing a very short release window.
        output.native_short_hop =
            buttons & SEQUENCE_JUMP_BUTTONS != 0 && (frames == 1 || buttons & MAPPER_A != 0);
        Step::Output(output)
    }
    fn step_face(&mut self, d: Direction, f: &Frame) -> Step {
        // Opponent/ledge references remain absolute targets. A
        // crossing while native recovery prevents turning must not
        // leave Face waiting for the opponent's old direction.
        if matches!(
            d,
            Direction::Opponent
                | Direction::AwayFromOpponent
                | Direction::Ledge
                | Direction::SavedLedge
                | Direction::AwayFromLedge
        ) {
            self.direction = f.direction(d);
        }
        let limit = f32::from(self.sequence.spatial_timeout);
        if f.elapsed <= limit && facing_satisfied(f.ctx, self.direction) {
            Step::Advance(f.now)
        } else if f.elapsed >= limit {
            Step::End("face_timeout")
        } else {
            Step::Output(controls([self.direction * 0.3, 0.0], 0))
        }
    }
    /// Shared stop conditions of ground locomotion toward `self.direction`.
    fn walk_blocked(&self, f: &Frame) -> bool {
        f.elapsed >= f32::from(self.sequence.spatial_timeout)
            || !f.grounded()
            || !f.safe_ground(self.direction > 0.0)
    }
    fn step_walk(&self, units: f32, strength: f32, min_gap: Option<f32>, f: &Frame) -> Step {
        let dir = self.direction;
        let distance = (f.ctx.position[0] - self.origin) * dir;
        let gap = f.enemy_dx() * dir;
        let speed = (f.ctx.velocity[0] * dir).max(0.0);
        let stopping = if min_gap.is_some() { speed + stopping_distance(f.ctx, speed) } else { 0.0 };
        if dir == 0.0 || distance + stopping >= units || min_gap.is_some_and(|min| gap <= min + stopping) {
            Step::Advance(f.now)
        } else if self.walk_blocked(f) {
            Step::End("unsafe_ground_or_air")
        } else {
            Step::Output(controls([dir * strength, 0.0], 0))
        }
    }
    fn step_ledge_position(&self, strength: f32, tolerance: f32, brake: f32, frames: u16, f: &Frame) -> Step {
        let ctx = f.ctx;
        let dx = self.origin - ctx.position[0];
        if !dx.is_finite() || !ctx.velocity[0].is_finite() {
            return Step::End("ledge_position_unavailable");
        }
        if ledge_arrived(ctx, self.origin, tolerance, brake) {
            return Step::Advance(f.now);
        }
        let dir = dx.signum();
        if !f.grounded() || !f.safe_ground(dir > 0.) || f.elapsed >= f32::from(frames) {
            return Step::End("ledge_position_timeout_or_unsafe_ground");
        }
        let speed = (ctx.velocity[0] * dir).max(0.);
        let stopping = stopping_distance(ctx, speed);
        let input = if brake > 0.
            && (dx.abs() <= tolerance || speed > 0. && dx.abs() <= stopping + speed + tolerance)
        {
            0.
        } else if brake > 0. && dx.abs() < brake {
            (strength * dx.abs() / brake).clamp(0.3, strength)
        } else {
            strength
        };
        Step::Output(controls([dir * input, 0.], 0))
    }
    fn step_range(&self, range: RangeCheck, f: &Frame) -> Step {
        let max = match range {
            RangeCheck::Verify(value) => value,
            RangeCheck::FighterGrabRange | RangeCheck::FighterGrabRangeInstant => {
                if !f.grab_reach.is_finite() || f.grab_reach <= 0.0 {
                    return Step::End("range_check_failed");
                }
                f.grab_reach
            }
            RangeCheck::Ignore => return Step::Advance(f.now),
        };
        let waiting = range == RangeCheck::FighterGrabRange;
        let limit = f32::from(self.sequence.spatial_timeout);
        if waiting && f.elapsed > limit {
            return Step::End("range_check_failed");
        }
        let grab_next = matches!(range, RangeCheck::FighterGrabRange | RangeCheck::FighterGrabRangeInstant)
            && self.sequence.actions().get(usize::from(self.cursor) + 1).is_some_and(|a| a.requests_grab());
        let in_range = if grab_next {
            // A roll can change sides between R and the first catch slot.
            // Check the target at contact, in the fighter's current facing.
            let Some(startup) = f.grab_startup else { return Step::End("range_check_failed"); };
            let time = startup + f.ctx.input_delay;
            f.grounded() && f.enemy.situation == situation::GROUND
                && (0.0..=120.).contains(&f.ctx.input_delay)
                && f.enemy.vulnerable_in.is_none_or(|first| (0.0..=time).contains(&first))
                && crate::shared::observations::trajectory::Motion::contact_offset(&f.ctx, &f.enemy, time)
                    .is_some_and(|[x, y]| x * f.ctx.facing > 0. && x.abs() <= max
                        && y.abs() <= max.min(10. * f.ctx.grab_scale.unwrap_or(0.)))
        } else {
            f.enemy_dx().abs() <= max
        };
        if in_range {
            Step::Advance(f.now)
        } else if !waiting || f.elapsed >= limit {
            Step::End("range_check_failed")
        } else if shielding(f.ctx.status) {
            Step::Output(guard_hold())
        } else {
            Step::Output(neutral())
        }
    }
}
