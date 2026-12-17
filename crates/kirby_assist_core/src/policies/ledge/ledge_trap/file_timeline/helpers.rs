//! Pure action classification, facing, geometry and controller packets.
use super::*;

/// Bit `i` is set when `pred` holds for action `i`.
pub(super) fn step_mask(actions: &[Action], pred: impl Fn(&Action) -> bool) -> u32 {
    actions
        .iter()
        .enumerate()
        .filter(|(_, action)| pred(action))
        .fold(0, |mask, (index, _)| mask | 1 << index)
}
/// Whether any marked step is at or after the cursor.
pub(super) fn steps_remain(mask: u32, cursor: u8) -> bool {
    mask.checked_shr(u32::from(cursor))
        .is_some_and(|rest| rest != 0)
}
pub(super) fn needs_opponent(action: Action, anchor: Option<[f32; 2]>) -> bool {
    let direction_needs_opponent = |d| {
        matches!(d, Direction::Opponent | Direction::AwayFromOpponent)
            || d == Direction::Ledge && !anchor.is_some_and(finite2)
    };
    match action {
        Action::OpponentInput { .. }
        | Action::Chase { .. }
        | Action::Approach { .. }
        | Action::IfFacingOpponent { .. } => true,
        Action::Walk {
            min_gap: Some(_), ..
        } => true,
        Action::Face(d)
        | Action::Walk { direction: d, .. }
        | Action::Run { direction: d, .. }
        | Action::Drift { direction: d, .. } => direction_needs_opponent(d),
        Action::Controller {
            reference,
            cstick_reference,
            ..
        } => reference == InputReference::Opponent || cstick_reference == InputReference::Opponent,
        Action::Range(range) => range != RangeCheck::Ignore,
        Action::Check { condition, .. } => condition.needs_enemy(),
        _ => false,
    }
}

/// Steps that read the opponent or ground observations.
pub(super) fn is_spatial(action: &Action) -> bool {
    use InputReference::Opponent as Reference;
    matches!(
        action,
        Action::OpponentInput { .. }
            | Action::Face(_)
            | Action::Walk { .. }
            | Action::Run { .. }
            | Action::Chase { .. }
            | Action::Approach { .. }
            | Action::Drift { .. }
            | Action::Range(_)
            | Action::IfFacingOpponent { .. }
            | Action::LedgePosition { .. }
            | Action::Controller {
                reference: Reference,
                ..
            }
            | Action::Controller {
                cstick_reference: Reference,
                ..
            }
    ) || matches!(action, Action::Check { condition, .. } if condition.needs_enemy())
}
/// Checks whether moves on ground.
pub(super) fn moves_on_ground(action: &Action) -> bool {
    matches!(
        action,
        Action::Chase { .. }
            | Action::Walk { .. }
            | Action::Run { .. }
            | Action::LedgePosition { .. }
            | Action::Approach {
                airborne: false,
                ..
            }
    )
}
/// Determines whether saved ledge.
/// Checks whether saved ledge.
pub(super) fn needs_saved_ledge(action: Action) -> bool {
    let saved = |d| matches!(d, Direction::SavedLedge | Direction::AwayFromLedge);
    match action {
        Action::LedgePosition { .. } => true,
        Action::Face(d)
        | Action::Walk { direction: d, .. }
        | Action::Run { direction: d, .. }
        | Action::Drift { direction: d, .. } => saved(d),
        _ => false,
    }
}
/// Steps that wait on live native facts and are re-evaluated every poll.
pub(super) fn is_predicate(action: Action) -> bool {
    is_waiting_predicate(action)
        || matches!(
            action,
            Action::Walk { .. }
                | Action::Run { .. }
                | Action::Chase { .. }
                | Action::Approach { .. }
                | Action::Drift { .. }
                | Action::LedgePosition { .. }
        )
}
/// Predicates with no scheduled input boundary a observation gap could miss.
pub(super) fn is_waiting_predicate(action: Action) -> bool {
    matches!(
        action,
        Action::Face(_)
            | Action::Range(_)
            | Action::Check { .. }
            | Action::ShieldUntilBlock(_)
            | Action::LedgePosition { .. }
    )
}
/// A spatial action whose goal already holds performs no input at all.
pub(super) fn satisfied_on_entry(action: Action, f: &Frame) -> bool {
    match action {
        Action::Face(d) => facing_satisfied(f.ctx, f.direction(d)),
        Action::LedgePosition {
            offset,
            tolerance,
            brake,
            ..
        } => ledge_goal(f.ctx, f.anchor, f.inward, offset)
            .is_some_and(|goal| ledge_arrived(f.ctx, goal, tolerance, brake)),
        Action::Chase { gap, .. } | Action::Approach { gap, .. } => f.enemy_dx().abs() <= gap,
        _ => false,
    }
}
/// Checks whether facing satisfied.
pub(super) fn facing_satisfied(ctx: GameplayContext, desired: f32) -> bool {
    desired == 0. || ctx.facing * desired > 0.5
}

/// Literal controller content of an input action.
#[derive(Clone, Copy)]
pub(super) struct Literal {
    pub(super) buttons: u32,
    pub(super) stick: [f32; 2],
    pub(super) cstick: [f32; 2],
    /// Frames (or tap pulse width) the content is held.
    pub(super) hold: u16,
}
/// Gets literal if it is available.
pub(super) fn literal(action: Action) -> Option<Literal> {
    let (buttons, stick, cstick, hold) = match action {
        Action::Input {
            buttons,
            stick,
            frames,
            ..
        }
        | Action::OpponentInput {
            buttons,
            stick,
            frames,
        } => (buttons, stick, [0.; 2], u16::from(frames)),
        Action::Tap {
            buttons,
            stick,
            hold,
            ..
        } => (buttons, stick, [0.; 2], u16::from(hold)),
        Action::Controller {
            buttons,
            stick,
            cstick,
            frames,
            ..
        } => (buttons, stick, cstick, u16::from(frames)),
        Action::CStick { stick, frames } => (0, [0.; 2], stick, u16::from(frames)),
        _ => return None,
    };
    Some(Literal {
        buttons,
        stick,
        cstick,
        hold,
    })
}

// Compile flat branch destinations once. Executing a condition is one bounded
// lookup; no per-frame scan, allocation or synthetic input frame is needed.
/// Gets the facing jumps result.
pub(super) fn facing_jumps(actions: &[Action]) -> [u8; MAX_ACTIONS] {
    let mut jumps = [u8::MAX; MAX_ACTIONS];
    let mut open = None;
    let mut other = None;
    for (i, a) in actions.iter().enumerate() {
        match a {
            Action::IfFacingLedge { .. } | Action::IfFacingOpponent { .. } => {
                open = Some(i);
                other = None;
            }
            Action::ElseFacing => {
                if let Some(start) = open {
                    jumps[start] = (i + 1) as u8;
                    other = Some(i);
                }
            }
            Action::EndFacing => {
                if let Some(start) = open.take() {
                    if let Some(other) = other.take() {
                        jumps[other] = (i + 1) as u8;
                    } else {
                        jumps[start] = (i + 1) as u8;
                    }
                }
            }
            _ => {}
        }
    }
    jumps
}
/// Distance a grounded fighter coasts to rest while braking from `speed`.
pub(super) fn stopping_distance(ctx: GameplayContext, speed: f32) -> f32 {
    ctx.ground_brake
        .filter(|b| b.is_finite() && *b > 0.)
        .map_or(0., |b| speed * speed / (2. * b))
}
/// Checks whether ledge arrived.
pub(super) fn ledge_arrived(ctx: GameplayContext, goal: f32, tolerance: f32, brake: f32) -> bool {
    if (ctx.position[0] - goal).abs() > tolerance || !ctx.velocity[0].is_finite() {
        return false;
    }
    brake == 0.
        || ctx.velocity[0] == 0.
        || ctx
            .ground_brake
            .filter(|b| b.is_finite() && *b > 0.)
            .is_some_and(|b| {
                (ctx.position[0] + ctx.velocity[0] * ctx.velocity[0].abs() / (2. * b) - goal).abs()
                    <= tolerance
            })
}
/// Gets ledge goal if it is available.
pub(super) fn ledge_goal(
    ctx: GameplayContext,
    anchor: Option<[f32; 2]>,
    inward: f32,
    offset: f32,
) -> Option<f32> {
    let anchor = anchor.filter(|p| finite2(*p))?;
    if !ctx.position[0].is_finite() || !inward.is_finite() || !offset.is_finite() {
        return None;
    }
    if offset == 0. {
        return Some(anchor[0]);
    }
    let side = if inward.abs() >= 0.5 {
        inward.signum()
    } else {
        let dx = ctx.position[0] - anchor[0];
        if dx.abs() <= 0.001 {
            return None;
        }
        dx.signum()
    };
    let goal = anchor[0] + side * offset;
    goal.is_finite().then_some(goal)
}
/// Gets the shield grab input result.
pub(super) fn shield_grab_input(
    status: i32,
    out: ControllerOutput,
    right: [f32; 2],
) -> ControllerOutput {
    if out.requested & SEQUENCE_GRAB_BUTTONS != 0 {
        crate::policies::out_of_shield::direct_shield_input(status, out, right)
    } else {
        out
    }
}
/// Checks whether shielding.
pub(super) fn shielding(status: i32) -> bool {
    matches!(status, GUARD_ON | GUARD | GUARD_DAMAGE)
}
/// Checks whether condition met.
pub(super) fn condition_met(
    condition: Condition,
    ctx: GameplayContext,
    enemy: Option<Opponent>,
    value: f32,
) -> bool {
    match condition {
        Condition::SelfGrounded => return ctx.situation == situation::GROUND,
        Condition::SelfAirborne => return ctx.situation == situation::AIR,
        _ => {}
    }
    let Some(enemy) = enemy else {
        return false;
    };
    use Condition::*;
    let dx = enemy.position[0] - ctx.position[0];
    let distance = match condition {
        EnemyGrounded => return enemy.situation == situation::GROUND,
        EnemyAirborne => return enemy.situation == situation::AIR,
        EnemyShielding => return shielding(enemy.status),
        EnemyNotShielding => return enemy.status >= 0 && !shielding(enemy.status),
        EnemyInFront => return facing_toward(ctx, enemy.position[0]) == Some(true),
        EnemyBehind => return facing_toward(ctx, enemy.position[0]) == Some(false),
        EnemyWithin | EnemyOutside => dx.abs(),
        EnemyYWithin | EnemyYOutside => (enemy.position[1] - ctx.position[1]).abs(),
        // One simulation frame of relative motion, including crossovers.
        EnemyNextXWithin | EnemyNextXOutside => (dx + (enemy.velocity[0] - ctx.velocity[0])).abs(),
        SelfGrounded | SelfAirborne => unreachable!(),
    };
    if !distance.is_finite() || !value.is_finite() || value < 0. {
        return false;
    }
    if condition.is_max_distance() {
        distance <= value
    } else {
        distance >= value
    }
}
pub(super) fn buffers_after_shield_release(action: Action) -> bool {
    literal(action).is_some_and(|input| {
        input.buttons & SEQUENCE_GUARD_INPUTS == 0
            && (input.buttons & (MAPPER_A | MAPPER_B) != 0 || input.cstick != [0.; 2])
    })
}

// Normalize only the copied input decision; never change native fighter status.
pub(super) fn shield_input_status(ctx: GameplayContext) -> i32 {
    if ctx.status == GUARD_DAMAGE
        && !ctx.stopped
        && ctx.shield_stun_frames.is_some_and(|frames| frames <= 0)
    {
        GUARD
    } else {
        ctx.status
    }
}

// Native statuses: guard-on, guard, guard-off, guard-damage.
/// Checks whether shield handoff needed.
pub(super) fn shield_handoff_needed(action: Action, status: i32, ground: i32) -> bool {
    if ground != situation::GROUND || !(GUARD_ON..=GUARD_DAMAGE).contains(&status) {
        return false;
    }
    let Some(Literal {
        buttons,
        stick,
        cstick,
        ..
    }) = literal(action)
    else {
        // Checks/waits and explicit shield actions keep their semantics.
        return matches!(
            action,
            Action::Face(_)
                | Action::Walk { .. }
                | Action::Run { .. }
                | Action::LedgePosition { .. }
                | Action::Drift { .. }
                | Action::Chase { .. }
                | Action::Approach { .. }
        );
    };
    if buttons & SEQUENCE_GUARD_BUTTONS != 0 {
        return false;
    }
    if buttons == 0 && stick == [0.; 2] && cstick == [0.; 2] {
        return false;
    }
    if matches!(status, GUARD_OFF | GUARD_DAMAGE) {
        return true;
    }
    !crate::policies::out_of_shield::is_direct_shield_cancel(buttons, stick, cstick)
}
/// Gets the cstick buttons result.
pub(super) fn cstick_buttons(stick: [f32; 2]) -> u32 {
    (if stick[0] > 0. {
        MAPPER_RIGHT_STICK_RIGHT
    } else if stick[0] < 0. {
        MAPPER_RIGHT_STICK_LEFT
    } else {
        0
    }) | (if stick[1] > 0. {
        MAPPER_RIGHT_STICK_UP
    } else if stick[1] < 0. {
        MAPPER_RIGHT_STICK_DOWN
    } else {
        0
    })
}
/// Gets the controls result.
pub(super) fn controls(stick: [f32; 2], requested: u32) -> ControllerOutput {
    ControllerOutput {
        consume_trigger: true,
        owned: SEQUENCE_BUTTONS,
        stick: Some(stick),
        requested,
        ..ControllerOutput::default()
    }
}
/// Gets the neutral result.
pub(super) fn neutral() -> ControllerOutput {
    controls([0.0; 2], 0)
}
/// Gets the guard hold result.
pub(super) fn guard_hold() -> ControllerOutput {
    controls([0.0; 2], MAPPER_ZR)
}
/// Whether the fighter faces `target_x`; unknown when level with it or when
/// the facing is not a real left/right.
pub(super) fn facing_toward(ctx: GameplayContext, target_x: f32) -> Option<bool> {
    let dot = (target_x - ctx.position[0]) * ctx.facing;
    (dot.is_finite() && ctx.facing.abs() >= 0.5 && dot.abs() > 0.001).then_some(dot > 0.0)
}
/// Gets facing saved ledge if it is available.
pub(super) fn facing_saved_ledge(ctx: GameplayContext, anchor: Option<[f32; 2]>) -> Option<bool> {
    let anchor = anchor.filter(|p| finite2(*p))?;
    facing_toward(ctx, anchor[0])
}

/// Gets the direction result.
pub(super) fn direction(
    d: Direction,
    ctx: GameplayContext,
    enemy: Opponent,
    anchor: Option<[f32; 2]>,
    inward: f32,
) -> f32 {
    let toward = |x: f32| {
        let dx = x - ctx.position[0];
        if dx.abs() < 0.001 {
            0.0
        } else {
            dx.signum()
        }
    };
    match d {
        Direction::Opponent => toward(enemy.position[0]),
        Direction::AwayFromOpponent => -toward(enemy.position[0]),
        Direction::Ledge => toward(anchor.map_or(enemy.position[0], |p| p[0])),
        Direction::Inward => {
            if inward.abs() < 0.5 {
                0.0
            } else {
                inward.signum()
            }
        }
        Direction::Outward => {
            if inward.abs() < 0.5 {
                0.0
            } else {
                -inward.signum()
            }
        }
        Direction::Facing => ctx.facing.signum(),
        Direction::Backward => -ctx.facing.signum(),
        Direction::SavedLedge => anchor.map_or(0.0, |p| toward(p[0])),
        Direction::AwayFromLedge => anchor.map_or(0.0, |p| -toward(p[0])),
    }
}
