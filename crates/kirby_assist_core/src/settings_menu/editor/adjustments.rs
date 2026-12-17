//! Bounded action accessors and recipe field adjustments.
use super::*;

fn step(v: f32, delta: f32, min: f32, max: f32) -> f32 {
    ((v + delta).clamp(min, max) * 100.).round() / 100.
}
fn byte(v: &mut u8, up: bool, min: u8) {
    *v = if up {
        v.saturating_add(1)
    } else {
        v.saturating_sub(1).max(min)
    };
}
/// 16-bit frame counts share one ceiling.
fn wide(v: &mut u16, up: bool, min: u16) {
    *v = if up {
        v.saturating_add(1)
            .min(crate::sequence_config::MAX_SEQUENCE_FRAME_COUNT)
    } else {
        v.saturating_sub(1).max(min)
    };
}
pub(super) fn direction(v: &mut D, up: bool, onstage: bool) {
    let mut i = DIRECTIONS.iter().position(|d| d == v).unwrap_or(0);
    for _ in 0..DIRECTIONS.len() {
        i = cycle(i, DIRECTIONS.len(), up);
        if !onstage || !Action::Face(DIRECTIONS[i]).needs_ledge() {
            *v = DIRECTIONS[i];
            break;
        }
    }
}
// Each editable parameter has exactly one accessor; editing, display and
// validation all read the same location so they cannot drift apart.
/// The action's main duration in frames and its lowest allowed value.
pub(super) fn frames_mut(a: &mut Action) -> Option<(&mut u8, u8)> {
    match a {
        Action::Input { frames, .. }
        | Action::OpponentInput { frames, .. }
        | Action::Controller { frames, .. }
        | Action::CStick { frames, .. }
        | Action::Chase { frames, .. }
        | Action::Approach { frames, .. }
        | Action::Drift { frames, .. }
        | Action::ShieldUntilBlock(frames) => Some((frames, 1)),
        Action::Wait(frames) | Action::Check { wait: frames, .. } => Some((frames, 0)),
        _ => None,
    }
}
/// Returns the configured frame count.
pub(super) fn frames(mut a: Action) -> Option<u8> {
    frames_mut(&mut a).map(|(frames, _)| *frames)
}
/// Returns mutable access to the stick value.
fn stick_mut(a: &mut Action) -> Option<&mut [f32; 2]> {
    match a {
        Action::Input { stick, .. }
        | Action::OpponentInput { stick, .. }
        | Action::Controller { stick, .. }
        | Action::CStick { stick, .. } => Some(stick),
        _ => None,
    }
}
/// Returns mutable access to the direction value.
pub(super) fn direction_mut(a: &mut Action) -> Option<&mut D> {
    match a {
        Action::Face(d)
        | Action::Walk { direction: d, .. }
        | Action::Run { direction: d, .. }
        | Action::Drift { direction: d, .. } => Some(d),
        _ => None,
    }
}
/// A bounded number edited in steps of `scale` per button press.
struct Scalar<'a> {
    value: &'a mut f32,
    min: f32,
    max: f32,
    scale: f32,
}
/// Returns mutable access to the scalar value.
fn scalar_mut(a: &mut Action, field: Field) -> Option<Scalar<'_>> {
    let (value, min, max, scale) = match (a, field) {
        (Action::Controller { cstick, .. }, Field::CX(_)) => (&mut cstick[0], -1., 1., 0.01),
        (Action::Controller { cstick, .. }, Field::CY(_)) => (&mut cstick[1], -1., 1., 0.01),
        (a, Field::X(_)) => (&mut stick_mut(a)?[0], -1., 1., 0.01),
        (a, Field::Y(_)) => (&mut stick_mut(a)?[1], -1., 1., 0.01),
        (Action::LedgePosition { strength, .. }, Field::Strength(_)) => (strength, 0.3, 1., 0.01),
        (Action::Chase { strength, .. } | Action::Drift { strength, .. }, Field::Strength(_)) => {
            (strength, 0., 1., 0.01)
        }
        (
            Action::Approach {
                strength, airborne, ..
            },
            Field::Strength(_),
        ) => (strength, 0.1, if *airborne { 1. } else { 0.95 }, 0.01),
        (Action::Walk { strength, .. }, Field::Strength(_)) => (strength, 0.1, 0.95, 0.01),
        (Action::LedgePosition { tolerance, .. }, Field::Tolerance(_)) => (tolerance, 0., 20., 0.1),
        (Action::LedgePosition { brake, .. }, Field::Brake(_)) => (brake, 0., 100., 0.5),
        (Action::LedgePosition { offset, .. }, Field::Distance(_)) => (offset, 0., 200., 1.),
        (
            Action::Walk { units: value, .. }
            | Action::Run { units: value, .. }
            | Action::Check { value, .. },
            Field::Distance(_),
        ) => (value, 0., 100., 1.),
        (Action::Range(RangeCheck::Verify(value)), Field::Distance(_)) => (value, 0., 60., 1.),
        (Action::Chase { gap, .. }, Field::Gap(_)) => (gap, 0., 100., 1.),
        (Action::Approach { gap, .. }, Field::Gap(_)) => (gap, 0., 60., 1.),
        _ => return None,
    };
    Some(Scalar {
        value,
        min,
        max,
        scale,
    })
}
/// Gets scalar if it is available.
pub(super) fn scalar(mut a: Action, field: Field) -> Option<f32> {
    scalar_mut(&mut a, field).map(|s| *s.value)
}
fn cycle_tap_input(action: &mut Action, up: bool) {
    let Action::Tap { buttons, stick, .. } = action else {
        return;
    };
    let current = TAP_BUTTONS
        .iter()
        .position(|(button, axes, _)| button == buttons && axes == stick);
    let index = match current {
        Some(i) => cycle(i, TAP_BUTTONS.len(), up),
        None if up => 0,
        None => TAP_BUTTONS.len() - 1,
    };
    (*buttons, *stick, _) = TAP_BUTTONS[index];
}
fn adjust_action(action: &mut Action, field: Field, up: bool, onstage: bool) {
    let delta = if up { 1. } else { -1. };
    match (&mut *action, field) {
        (Action::Check { condition, .. }, Field::Measure(_)) => {
            if let Some(choices) = condition.distance_choices() {
                let current = choices.iter().position(|c| c == condition).unwrap();
                *condition = choices[cycle(current, choices.len(), up)];
            }
        }
        (_, Field::TapButtons(_)) => cycle_tap_input(action, up),
        (Action::Tap { hold, .. }, Field::TapHold(_)) => byte(hold, up, 1),
        (Action::Tap { gap, .. }, Field::TapGap(_)) => byte(gap, up, 1),
        (Action::Tap { frames, .. }, Field::Duration(_))
        | (Action::LedgePosition { frames, .. }, Field::PositionTimeout(_)) => wide(frames, up, 1),
        (_, Field::Duration(_)) => {
            if let Some((frames, min)) = frames_mut(action) {
                byte(frames, up, min);
            }
        }
        (Action::Walk { min_gap, .. }, Field::Gap(_)) => {
            let old = min_gap.unwrap_or(0.);
            *min_gap = if !up && old == 0. {
                None
            } else {
                Some(step(old, delta, 0., 60.))
            };
        }
        (_, Field::Direction(_)) => {
            if let Some(d) = direction_mut(action) {
                direction(d, up, onstage);
            }
            if let Action::Walk {
                direction, min_gap, ..
            } = action
            {
                if *direction != D::Opponent {
                    *min_gap = None;
                }
            }
        }
        _ => {
            if let Some(Scalar {
                value,
                min,
                max,
                scale,
            }) = scalar_mut(action, field)
            {
                *value = step(*value, delta * scale, min, max);
            }
        }
    }
}
fn adjust_reference(recipe: &mut Recipe, index: usize, right: bool, up: bool) {
    let old = input_reference(recipe.sequence.actions[index], right);
    let current = IR::ALL.iter().position(|value| *value == old).unwrap_or(0);
    let next = cycle(current, IR::ALL.len(), up);
    set_input_reference(&mut recipe.sequence.actions[index], IR::ALL[next], right);
}

fn adjust_action_kind(recipe: &mut Recipe, index: usize, up: bool) {
    let count = PRESETS.len() + recipe.imported.len();
    let mut kind = recipe.kinds[index];
    for _ in 0..count {
        kind = cycle(kind, count, up);
        let action = recipe.action_for(kind);
        if !recipe.sequence.reaction.active() || !action.needs_ledge() {
            recipe.kinds[index] = kind;
            recipe.sequence.actions[index] = action;
            break;
        }
    }
}

/// Toggles the shield hold.
fn toggle_shield_hold(recipe: &mut Recipe, index: usize) {
    match &mut recipe.sequence.actions[index] {
        Action::Input { frames, .. } => *frames = if *frames == 0 { 4 } else { 0 },
        Action::ShieldUntilManual => {
            let shield = key(MAPPER_ZR, 0., 0., 4);
            recipe.sequence.actions[index] = shield;
            recipe.kinds[index] = recipe.kind_for(shield);
        }
        _ => {}
    }
}

fn adjust_slots(recipe: &mut Recipe, up: bool) {
    let len = usize::from(recipe.sequence.len);
    if up && len < MAX_ACTIONS {
        recipe.sequence.len += 1;
    } else if !up && len > 1 && recipe.unused(len - 1) {
        recipe.sequence.len -= 1;
    }
}

pub(super) fn adjust_field(recipe: &mut Recipe, field: Field, up: bool, onstage: bool) -> bool {
    match field {
        Field::Reaction(0) => return false,
        Field::Reaction(index) => recipe.sequence.reaction.adjust(index, up),
        Field::WhileHeld => recipe.sequence.while_held = !recipe.sequence.while_held,
        Field::GroundOnly => recipe.sequence.ground_only = !recipe.sequence.ground_only,
        Field::Buttons(_) => return false,
        Field::Reference(index) => adjust_reference(recipe, index, false, up),
        Field::CReference(index) => adjust_reference(recipe, index, true, up),
        Field::Timeout => wide(&mut recipe.sequence.timeout, up, 1),
        Field::SpatialTimeout => wide(&mut recipe.sequence.spatial_timeout, up, 1),
        Field::Start => wide(&mut recipe.sequence.start_delay, up, 0),
        Field::Slots => adjust_slots(recipe, up),
        Field::Before(index) => byte(&mut recipe.before[index], up, 0),
        Field::Kind(index) => adjust_action_kind(recipe, index, up),
        Field::ShieldHold(index) => toggle_shield_hold(recipe, index),
        other => {
            if let Some(index) = field_slot(other) {
                adjust_action(&mut recipe.sequence.actions[index], other, up, onstage);
            }
        }
    }
    true
}
