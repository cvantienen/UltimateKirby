//! Lazy, in-memory recipe edits. No parsing, I/O, or allocation in execution.
use super::cycle;
use crate::sequence_config::{
    Action, Condition, Direction as D, InputReference as IR, RangeCheck, Sequence, MAX_ACTIONS,
};
use crate::shared::native_input::*;
use std::collections::BTreeMap;
use std::fmt::Write;
#[path = "editor/adjustments.rs"]
mod adjustments;
#[cfg(test)]
use adjustments::direction;
use adjustments::{adjust_field, direction_mut, frames, frames_mut, scalar};
#[path = "editor/commands.rs"]
mod commands;
pub(super) use commands::TOOLS;
#[path = "editor/presentation.rs"]
mod presentation;
pub use presentation::Field as RecipeField;
use presentation::{field_slot, field_value, fields, recipe_panel, Field};
#[cfg(test)]
use presentation::{schedule_summary, scheduled_frames};

/// Builds the lookup key for the observed state.
/// Creates the key used to find this state.
const fn key(buttons: u32, x: f32, y: f32, frames: u8) -> Action {
    Action::Input {
        buttons,
        stick: [x, y],
        frames,
        relative: true,
    }
}
/// Host workbench picker uses exactly the actions offered by the in-game editor.
pub fn action_presets() -> impl Iterator<Item = (&'static str, &'static str, Action)> {
    PRESETS.iter().filter_map(|&(name, action)| {
        (action != Action::Empty).then(|| (commands::GROUPS[commands::group(action)], name, action))
    })
}

const fn check(condition: Condition, value: f32) -> Action {
    Action::Check {
        condition,
        value,
        wait: 0,
    }
}
/// `PRESETS` is a configuration value used by the Smash runtime.
const PRESETS: &[(&str, Action)] = &[
    ("Empty", Action::Empty),
    ("Short hop", key(MAPPER_X, 0., 0., 1)),
    ("Full hop hold", key(MAPPER_X, 0., 0., 4)),
    ("Neutral A / Nair", key(MAPPER_A, 0., 0., 4)),
    ("Short hop Nair", key(MAPPER_X | MAPPER_A, 0., 0., 4)),
    ("Forward A (Fair / Fsmash)", key(MAPPER_A, 1., 0., 4)),
    ("Bair", key(MAPPER_A, -1., 0., 4)),
    ("Up A (Uair / Usmash)", key(MAPPER_A, 0., 1., 4)),
    ("Down A (Dair / Dsmash)", key(MAPPER_A, 0., -1., 4)),
    ("Short hop Fair", key(MAPPER_X | MAPPER_A, 1., 0., 4)),
    ("Short hop Bair", key(MAPPER_X | MAPPER_A, -1., 0., 4)),
    ("Short hop Uair", key(MAPPER_X | MAPPER_A, 0., 1., 4)),
    ("Short hop Dair", key(MAPPER_X | MAPPER_A, 0., -1., 4)),
    ("Ftilt", key(MAPPER_A, 0.6, 0., 4)),
    ("Utilt", key(MAPPER_A, 0., 0.6, 4)),
    ("Dtilt", key(MAPPER_A, 0., -0.6, 4)),
    ("Neutral B", key(MAPPER_B, 0., 0., 4)),
    ("Side B", key(MAPPER_B, 1., 0., 4)),
    ("Up B", key(MAPPER_B, 0., 1., 4)),
    ("Down B", key(MAPPER_B, 0., -1., 4)),
    ("Shield / air dodge", key(MAPPER_ZR, 0., 0., 4)),
    ("Grab / Zair", key(MAPPER_R, 0., 0., 4)),
    ("Dash", key(0, 1., 0., 4)),
    ("Crouch / fast fall", key(0, 0., -1., 4)),
    ("Roll forward", key(MAPPER_ZR, 1., 0., 4)),
    ("Roll backward", key(MAPPER_ZR, -1., 0., 4)),
    ("Spot dodge", key(MAPPER_ZR, 0., -1., 4)),
    ("Face direction", Action::Face(D::Opponent)),
    (
        "Walk to opponent",
        Action::Approach {
            airborne: false,
            strength: 0.8,
            frames: 30,
            gap: 10.,
        },
    ),
    (
        "Air approach",
        Action::Approach {
            airborne: true,
            strength: 0.5,
            frames: 12,
            gap: 3.,
        },
    ),
    (
        "Walk distance",
        Action::Walk {
            direction: D::Opponent,
            units: 8.,
            strength: 0.5,
            min_gap: None,
        },
    ),
    (
        "Run distance",
        Action::Run {
            direction: D::Opponent,
            units: 8.,
        },
    ),
    (
        "Drift",
        Action::Drift {
            direction: D::Opponent,
            strength: 0.25,
            frames: 20,
        },
    ),
    ("Wait for shield hit", Action::ShieldUntilBlock(90)),
    (
        "Check fighter grab reach",
        Action::Range(RangeCheck::FighterGrabRange),
    ),
    (
        "Check fighter grab reach instantly",
        Action::Range(RangeCheck::FighterGrabRangeInstant),
    ),
    (
        "C-stick",
        Action::CStick {
            stick: [1., 0.],
            frames: 4,
        },
    ),
    ("Check: I am grounded", check(Condition::SelfGrounded, 0.)),
    ("Check: I am airborne", check(Condition::SelfAirborne, 0.)),
    ("Check: enemy grounded", check(Condition::EnemyGrounded, 0.)),
    ("Check: enemy airborne", check(Condition::EnemyAirborne, 0.)),
    (
        "Check: enemy shielding",
        check(Condition::EnemyShielding, 0.),
    ),
    (
        "Check: enemy not shielding",
        check(Condition::EnemyNotShielding, 0.),
    ),
    ("Check: enemy in front", check(Condition::EnemyInFront, 0.)),
    ("Check: enemy behind", check(Condition::EnemyBehind, 0.)),
    (
        "Check: enemy X distance within",
        check(Condition::EnemyWithin, 10.),
    ),
    (
        "Check: enemy X distance outside",
        check(Condition::EnemyOutside, 10.),
    ),
    (
        "Repeated taps",
        Action::Tap {
            buttons: MAPPER_A,
            stick: [0., 0.],
            hold: 1,
            gap: 11,
            frames: 120,
        },
    ),
    (
        "Controller input",
        Action::Controller {
            buttons: 0,
            stick: [0.; 2],
            cstick: [0.; 2],
            frames: 4,
            reference: IR::Screen,
            cstick_reference: IR::Screen,
        },
    ),
    ("If facing ledge", Action::IfFacingLedge { away: false }),
    ("If back to ledge", Action::IfFacingLedge { away: true }),
    (
        "If facing opponent",
        Action::IfFacingOpponent { away: false },
    ),
    (
        "If back to opponent",
        Action::IfFacingOpponent { away: true },
    ),
    ("Otherwise (facing block)", Action::ElseFacing),
    (
        "Run to ledge offset",
        Action::LedgePosition {
            offset: 12.,
            strength: 1.,
            tolerance: 1.,
            brake: 6.,
            frames: 180,
        },
    ),
    ("End facing block", Action::EndFacing),
    (
        "Chase only if outside range",
        Action::Chase {
            gap: 30.,
            strength: 1.,
            frames: 14,
        },
    ),
];
/// `TAP_BUTTONS` is a configuration value used by the Smash runtime.
const TAP_BUTTONS: &[(u32, [f32; 2], &str)] = &[
    (MAPPER_A, [0., 0.], "A"),
    (MAPPER_B, [0., 0.], "B"),
    (MAPPER_X, [0., 0.], "Jump"),
    (MAPPER_R, [0., 0.], "Grab"),
    (MAPPER_ZR, [0., 0.], "Shield"),
    (MAPPER_A, [0.6, 0.], "Forward tilt"),
    (MAPPER_A, [0., 0.6], "Up tilt"),
    (MAPPER_A, [0., -0.6], "Down tilt"),
];
/// `DIRECTIONS` is a configuration value used by the Smash runtime.
const DIRECTIONS: [D; 8] = [
    D::Opponent,
    D::AwayFromOpponent,
    D::Inward,
    D::Outward,
    D::Facing,
    D::Backward,
    D::SavedLedge,
    D::AwayFromLedge,
];

/// Gets preset kind if it is available.
fn preset_kind(action: Action) -> Option<usize> {
    // Keep an edited action in its preset so users can keep editing its fields.
    PRESETS
        .iter()
        .position(|(_, preset)| *preset == action)
        .or_else(|| {
            PRESETS
                .iter()
                .position(|(_, preset)| same_preset_shape(action, *preset))
        })
}

/// Checks whether same preset shape.
fn same_preset_shape(action: Action, preset: Action) -> bool {
    if std::mem::discriminant(&action) != std::mem::discriminant(&preset) {
        return false;
    }
    match (action, preset) {
        (
            Action::Input {
                buttons,
                stick,
                relative,
                frames,
            },
            Action::Input {
                buttons: preset_buttons,
                stick: preset_stick,
                relative: preset_relative,
                frames: preset_frames,
            },
        ) => {
            buttons == preset_buttons
                && stick == preset_stick
                && relative == preset_relative
                && (buttons != MAPPER_X || frames == preset_frames)
        }
        (
            Action::Approach {
                airborne: action_airborne,
                ..
            },
            Action::Approach {
                airborne: preset_airborne,
                ..
            },
        ) => action_airborne == preset_airborne,
        (
            Action::Check {
                condition: action_condition,
                ..
            },
            Action::Check {
                condition: preset_condition,
                ..
            },
        ) => action_condition == preset_condition
            || action_condition.distance_choices().is_some_and(|choices| choices.contains(&preset_condition)),
        (
            Action::IfFacingLedge { away: action_away },
            Action::IfFacingLedge { away: preset_away },
        )
        | (
            Action::IfFacingOpponent { away: action_away },
            Action::IfFacingOpponent { away: preset_away },
        ) => action_away == preset_away,
        (Action::Range(action), Action::Range(preset)) => {
            std::mem::discriminant(&action) == std::mem::discriminant(&preset)
        }
        (Action::CStick { stick: action, .. }, Action::CStick { stick: preset, .. }) => {
            action == preset
        }
        (Action::Controller { .. }, _) => false,
        _ => true,
    }
}

/// Runtime Smash data carried by `Recipe`.
#[derive(Clone)]
struct Recipe {
    button_recipe: bool,
    sequence: Sequence,
    before: [u8; MAX_ACTIONS],
    kinds: [usize; MAX_ACTIONS],
    imported: Vec<Action>,
    edited: u32,
    modified: bool,
}
impl Recipe {
    /// Constructs a new value with the type’s initial state.
    fn new(mut sequence: Sequence) -> Self {
        sequence.len = sequence.len.min(MAX_ACTIONS as u8);
        // Folding waits across a branch marker can move a branch-local pause
        // into the other branch. Zero-frame waits cannot be represented as delays.
        // Keep explicit waits for either case or if expansion exceeds capacity.
        let original = sequence;
        let mut pending = 0usize;
        let mut expanded = 0usize;
        for action in original.actions() {
            match action {
                Action::Wait(frames) => pending += usize::from(*frames),
                _ => {
                    expanded += pending.div_ceil(255) + 1;
                    pending = 0;
                }
            }
        }
        expanded += pending.div_ceil(255);
        if expanded > MAX_ACTIONS
            || original.actions().iter().any(|a| {
                matches!(
                    a,
                    Action::Wait(0)
                        | Action::IfFacingLedge { .. }
                        | Action::IfFacingOpponent { .. }
                        | Action::ElseFacing
                        | Action::EndFacing
                )
            })
        {
            return Self::from_steps(sequence, [0; MAX_ACTIONS], original.len as usize);
        }
        sequence.actions.fill(Action::Empty);
        let mut before = [0; MAX_ACTIONS];
        let mut len = 0;
        let mut pending = 0usize;
        for action in original.actions() {
            if let Action::Wait(frames) = action {
                pending += usize::from(*frames);
                continue;
            }
            while pending > 255 {
                before[len] = 255;
                len += 1;
                pending -= 255;
            }
            before[len] = pending as u8;
            sequence.actions[len] = *action;
            len += 1;
            pending = 0;
        }
        while pending > 0 {
            before[len] = pending.min(255) as u8;
            len += 1;
            pending = pending.saturating_sub(255);
        }
        sequence.len = len as u8;
        Self::from_steps(sequence, before, len.max(6))
    }
    fn from_steps(mut sequence: Sequence, before: [u8; MAX_ACTIONS], kinds_len: usize) -> Self {
        sequence.len = sequence.len.max(6);
        let mut recipe = Self {
            button_recipe: false,
            sequence,
            before,
            kinds: [0; MAX_ACTIONS],
            imported: Vec::new(),
            edited: 0,
            modified: false,
        };
        for (i, action) in sequence.actions().iter().take(kinds_len).enumerate() {
            recipe.kinds[i] = recipe.kind_for(*action);
        }
        recipe
    }
    /// Picker index for an action: its preset, else its (deduplicated) saved-input entry.
    fn kind_for(&mut self, action: Action) -> usize {
        preset_kind(action).unwrap_or_else(|| {
            let index = self
                .imported
                .iter()
                .position(|saved| *saved == action)
                .unwrap_or_else(|| {
                    self.imported.push(action);
                    self.imported.len() - 1
                });
            PRESETS.len() + index
        })
    }
    fn action_for(&self, kind: usize) -> Action {
        match PRESETS.get(kind) {
            Some((_, preset)) => *preset,
            None => self.imported[kind - PRESETS.len()],
        }
    }
    /// Advances the state machine by one step.
    fn step(&self, slot: usize) -> (Action, u8, usize) {
        (
            self.sequence.actions[slot],
            self.before[slot],
            self.kinds[slot],
        )
    }
    fn changed_steps(&self, next: &Self) -> u32 {
        (0..usize::from(next.sequence.len))
            .filter(|&slot| self.step(slot) != next.step(slot))
            .fold(0, |mask, slot| mask | (1 << slot))
    }
    /// Sets the step.
    fn set_step(&mut self, slot: usize, (action, delay, kind): (Action, u8, usize)) {
        self.sequence.actions[slot] = action;
        self.before[slot] = delay;
        self.kinds[slot] = kind;
    }
    /// A slot with neither an action nor a delay; the only kind that may be dropped for room.
    fn unused(&self, slot: usize) -> bool {
        self.sequence.actions[slot] == Action::Empty && self.before[slot] == 0
    }
    /// Insert before `at`, shifting later steps down. `reuse_last` lets an unused final
    /// slot make room when all slots are taken. False (and unchanged) when full.
    fn insert_step(&mut self, at: usize, step: (Action, u8, usize), reuse_last: bool) -> bool {
        let mut len = usize::from(self.sequence.len);
        if len == MAX_ACTIONS && reuse_last && self.unused(len - 1) {
            len -= 1;
        }
        if len == MAX_ACTIONS {
            return false;
        }
        for i in (at..len).rev() {
            self.set_step(i + 1, self.step(i));
        }
        self.set_step(at, step);
        self.sequence.len = (len + 1) as u8;
        true
    }
    /// Remove a step, shifting later ones up; at least one slot always remains.
    fn remove_step(&mut self, slot: usize) {
        let len = usize::from(self.sequence.len);
        for i in slot..len - 1 {
            self.set_step(i, self.step(i + 1));
        }
        self.set_step(len - 1, (Action::Empty, 0, 0));
        self.sequence.len = len.saturating_sub(1).max(1) as u8;
    }
    fn compile(&self) -> Option<Sequence> {
        let mut result = Sequence {
            len: 0,
            actions: [Action::Empty; MAX_ACTIONS],
            ..self.sequence
        };
        for (i, action) in self.sequence.actions().iter().enumerate() {
            let delay = (self.before[i] > 0).then_some(Action::Wait(self.before[i]));
            let step = (*action != Action::Empty).then_some(*action);
            for a in delay.into_iter().chain(step) {
                if usize::from(result.len) == MAX_ACTIONS {
                    return None;
                }
                result.actions[usize::from(result.len)] = a;
                result.len += 1;
            }
        }
        Some(result)
    }
}
// Button, axis and duration edits can turn one preset into another.
fn current_preset(r: &Recipe, i: usize) -> Option<usize> {
    let kind = r.kinds[i];
    let action = r.sequence.actions[i];
    if PRESETS.get(kind).is_some_and(|(_, preset)| same_preset_shape(action, *preset)) {
        Some(kind)
    } else {
        preset_kind(action)
    }
}

fn distance_measure(condition: Condition) -> &'static str {
    match condition {
        Condition::EnemyYWithin | Condition::EnemyYOutside => "Y",
        Condition::EnemyNextXWithin | Condition::EnemyNextXOutside => "predicted X (+1f)",
        _ => "X",
    }
}

fn action_name(r: &Recipe, i: usize) -> String {
    let action = r.sequence.actions[i];
    if let Action::Check { condition, .. } = action {
        if condition.has_distance() {
            let comparison = if condition.is_max_distance() {
                "within (<=)"
            } else {
                "at least (>=)"
            };
            return format!("Check: enemy {} distance {comparison}", distance_measure(condition));
        }
    }
    match current_preset(r, i) {
        Some(kind) if !matches!(action, Action::Controller { .. }) => PRESETS[kind].0.into(),
        _ => describe_action(action),
    }
}
/// `INPUT_BUTTONS` is a configuration value used by the Smash runtime.
const INPUT_BUTTONS: &[(u32, &str)] = &[
    (MAPPER_A, "A"),
    (MAPPER_B, "B"),
    (MAPPER_X, "X"),
    (MAPPER_Y, "Y"),
    (MAPPER_L, "L"),
    (MAPPER_R, "R"),
    (MAPPER_ZL, "ZL"),
    (MAPPER_ZR, "ZR"),
];
/// Returns mutable access to the buttons value.
/// Provides mutable access to buttons.
fn buttons_mut(a: &mut Action) -> Option<&mut u32> {
    match a {
        Action::Input { buttons, .. }
        | Action::OpponentInput { buttons, .. }
        | Action::Controller { buttons, .. } => Some(buttons),
        _ => None,
    }
}
/// Gets input buttons if it is available.
fn input_buttons(mut a: Action) -> Option<u32> {
    buttons_mut(&mut a).map(|buttons| *buttons)
}
/// Button names joined by `+`; bits the picker cannot name stay visible as hex.
fn buttons_text(mask: u32, none: &str) -> String {
    let mut text = String::new();
    let mut push = |part: std::fmt::Arguments| {
        if !text.is_empty() {
            text.push('+');
        }
        let _ = text.write_fmt(part);
    };
    let mut known = 0;
    for (bit, name) in INPUT_BUTTONS {
        known |= bit;
        if mask & bit != 0 {
            push(format_args!("{name}"));
        }
    }
    if mask & !known != 0 {
        push(format_args!("0x{:X}", mask & !known));
    }
    if text.is_empty() {
        none.into()
    } else {
        text
    }
}
/// Gets the input reference result.
fn input_reference(a: Action, right: bool) -> IR {
    match a {
        Action::Controller {
            reference,
            cstick_reference,
            ..
        } => {
            if right {
                cstick_reference
            } else {
                reference
            }
        }
        Action::OpponentInput { .. } => IR::Opponent,
        Action::Input { relative: true, .. } => IR::Facing,
        _ => IR::Screen,
    }
}
/// Sets the input reference.
fn set_input_reference(a: &mut Action, r: IR, right: bool) {
    match a {
        Action::Controller {
            reference,
            cstick_reference,
            ..
        } => {
            if right {
                *cstick_reference = r
            } else {
                *reference = r
            }
        }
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
        } => {
            *a = if r == IR::Opponent {
                Action::OpponentInput {
                    buttons: *buttons,
                    stick: *stick,
                    frames: if *frames == 0 { 4 } else { *frames },
                }
            } else {
                Action::Input {
                    buttons: *buttons,
                    stick: *stick,
                    frames: *frames,
                    relative: r == IR::Facing,
                }
            };
        }
        _ => {}
    }
}
/// Gets the describe input result.
fn describe_input(buttons: u32, stick: [f32; 2], reference: &str, frames: u8) -> String {
    let mut text = format!(
        "{} | X:{:.0}% Y:{:.0}% ({reference}) | ",
        buttons_text(buttons, "Stick only"),
        stick[0] * 100.,
        stick[1] * 100.
    );
    if frames == 0 {
        text.push_str("until manual");
    } else {
        let _ = write!(text, "{frames}f");
    }
    text
}
/// Gets the describe action result.
fn describe_action(action: Action) -> String {
    match action {
        Action::Controller {
            buttons,
            stick,
            cstick,
            reference,
            cstick_reference,
            frames,
        } => format!(
            "{} | Left {:.0}%/{:.0}% {} | Right {:.0}%/{:.0}% {} | {frames}f",
            buttons_text(buttons, "None (stick only)"),
            stick[0] * 100.,
            stick[1] * 100.,
            reference.token(),
            cstick[0] * 100.,
            cstick[1] * 100.,
            cstick_reference.token()
        ),
        Action::LedgePosition {
            offset,
            strength,
            tolerance,
            brake,
            frames,
        } => format!(
            "Run to {offset} units inward from ledge | {:.0}% | tolerance {tolerance} | brake {brake} | max {frames}f",
            strength * 100.
        ),
        Action::IfFacingOpponent { away } => {
            if away {
                "If back to opponent (instant)".into()
            } else {
                "If facing opponent (instant)".into()
            }
        }
        Action::ElseFacing => "Otherwise (instant facing branch)".into(),
        Action::ShieldUntilManual => "Shield until manual takeover (saved input)".into(),
        Action::Range(RangeCheck::Verify(_)) => "Check opponent distance".into(),
        Action::Range(RangeCheck::Ignore) => "Skip range check (saved input)".into(),
        Action::OpponentInput {
            buttons,
            stick,
            frames,
        } => describe_input(buttons, stick, "opponent", frames),
        Action::Input {
            buttons,
            stick,
            relative,
            frames,
        } => describe_input(buttons, stick, if relative { "facing" } else { "screen" }, frames),
        other => format!("{other:?}"),
    }
}
/// The field under the cursor; the cursor may lag behind a field list that shrank.
fn focus(fields: &[Field], cursor: usize) -> Field {
    fields[cursor.min(fields.len() - 1)]
}
/// Runtime Smash data carried by `CopySource`.
pub(super) struct CopySource {
    pub slot: super::PresetSlot,
    pub index: usize,
    /// player-facing move/fighter name.
    pub name: String,
}

/// Runtime Smash data carried by `RecipeEditor`.
#[derive(Default)]
pub(super) struct RecipeEditor {
    modal: Option<commands::Modal>,
    return_modal: Option<commands::Modal>,
    step_clipboard: Option<Vec<(Action, u8)>>,
    range_start: Option<usize>,
    favorites: Vec<usize>,
    recent: Vec<usize>,
    insert_source: bool,
    copy_sources: Vec<CopySource>,
    copy_templates: Vec<String>,
    template_apply: Option<usize>,
    copy_requested: bool,
    copy_apply: Option<(super::PresetSlot, usize)>,
    /// D-pad auto-repeat state for the open command tool.
    command_hold: super::HoldRepeat,
    undo: std::collections::VecDeque<Box<((usize, usize), Recipe)>>,
    redo: std::collections::VecDeque<Box<((usize, usize), Recipe)>>,
    recipes: BTreeMap<(usize, usize), Recipe>,
    pub cursor: usize,
    compact_steps: bool,
    pub limited: bool,
    last_edit: Option<String>,
}
impl RecipeEditor {
    pub fn preview_panel(sequence: Sequence) -> super::RecipePanel {
        let recipe = Recipe::new(sequence);
        recipe_panel(&recipe, &fields(&recipe), None, false, None)
    }

    pub fn preview_timing(sequence: Sequence) -> Vec<(u32, bool)> {
        let mut segments = vec![(u32::from(sequence.start_delay), false)];
        segments.extend(
            sequence
                .actions()
                .iter()
                .filter(|action| **action != Action::Empty)
                .map(|action| {
                    let frames = presentation::scheduled_frames(*action);
                    let conditional = matches!(
                        action,
                        Action::IfFacingLedge { .. }
                            | Action::IfFacingOpponent { .. }
                            | Action::ElseFacing
                            | Action::EndFacing
                    );
                    (frames.unwrap_or(0), frames.is_none() || conditional)
                }),
        );
        segments
    }
    pub fn has(&self, key: (usize, usize)) -> bool {
        self.recipes.contains_key(&key)
    }
    pub fn custom() -> Sequence {
        Sequence {
            len: 6,
            ..Sequence::default()
        }
    }
    pub fn ensure(&mut self, key: (usize, usize), source: Sequence) {
        self.close_commands();
        self.range_start = None;
        self.recipes.entry(key).or_insert_with(|| {
            let mut r = Recipe::new(source);
            r.button_recipe = key.0 >= 5;
            r
        });
        self.cursor = 0;
        self.compact_steps = false;
        self.limited = false;
        self.last_edit = None;
    }
    pub(super) fn last_change(&self) -> Option<&str> {
        self.last_edit.as_deref()
    }

    pub(super) fn has_edits(&self) -> bool {
        self.recipes.values().any(|recipe| recipe.modified)
    }

    pub fn edited(&self, key: (usize, usize)) -> bool {
        self.recipes.get(&key).is_some_and(|r| r.modified)
    }
    /// Marks the saved.
    pub fn mark_saved(&mut self, key: (usize, usize)) {
        if let Some(r) = self.recipes.get_mut(&key) {
            r.modified = false;
            r.edited = 0;
        }
    }
    pub fn release_tools(&mut self) {
        self.close_commands();
        self.undo.clear();
        self.redo.clear();
        self.step_clipboard = None;
        self.last_edit = None;
    }
    /// Retains the recipes.
    pub fn retain_recipes(
        &mut self,
        mut retain: impl FnMut((usize, usize), Option<Sequence>, bool) -> bool,
    ) {
        self.recipes
            .retain(|key, recipe| retain(*key, recipe.compile(), recipe.modified));
    }
    /// Checks whether empty.
    pub fn is_empty(&self) -> bool {
        self.recipes.is_empty()
    }
    pub fn discard(&mut self, key: (usize, usize)) {
        self.clear_copy();
        self.undo.retain(|u| u.0 != key);
        self.redo.retain(|u| u.0 != key);
        self.modal = None;
        self.return_modal = None;
        self.recipes.remove(&key);
    }
    pub fn while_held(&self, key: (usize, usize)) -> Option<bool> {
        self.recipes.get(&key).map(|r| r.sequence.while_held)
    }
    pub fn compiled(&self, key: (usize, usize)) -> Option<Sequence> {
        self.recipes.get(&key).and_then(Recipe::compile)
    }
    pub(super) fn step_list_focused(&self) -> bool {
        self.compact_steps
    }

    pub fn focus_steps(&mut self, key: (usize, usize)) {
        if let Some(r) = self.recipes.get(&key) {
            self.compact_steps = !self.compact_steps;
            let fs = fields(r);
            let slot = field_slot(focus(&fs, self.cursor)).unwrap_or(0);
            self.cursor = fs.iter().position(|f| *f == Field::Kind(slot)).unwrap_or(0);
        }
    }
    pub fn focus_settings(&mut self, key: (usize, usize)) {
        self.compact_steps = false;
        if let Some(r) = self.recipes.get(&key) {
            self.cursor = fields(r).iter().position(|f| matches!(f, Field::WhileHeld | Field::GroundOnly | Field::Reaction(_) | Field::Timeout)).unwrap_or(0);
        }
    }
    pub fn navigate(&mut self, key: (usize, usize), down: bool) {
        if let Some(r) = self.recipes.get(&key) {
            let fs = fields(r);
            if self.compact_steps {
                let step = field_slot(focus(&fs, self.cursor)).unwrap_or(0);
                let next = cycle(step, usize::from(r.sequence.len), down);
                self.cursor = fs.iter().position(|f| *f == Field::Kind(next)).unwrap_or(0);
            } else {
                self.cursor = cycle(self.cursor, fs.len(), down);
            }
        }
    }
    pub(super) fn picker_field(&self, key: (usize, usize)) -> bool {
        matches!(self.focused_field(key), Some(Field::Kind(_) | Field::Buttons(_)))
    }

    pub fn repeatable(&self, key: (usize, usize)) -> bool {
        self.focused_field(key).is_some_and(|field| {
            !matches!(
                field,
                Field::Kind(_)
                    | Field::ShieldHold(_)
                    | Field::Measure(_)
                    | Field::Direction(_)
                    | Field::TapButtons(_)
                    | Field::WhileHeld
                    | Field::GroundOnly
                    | Field::Buttons(_)
                    | Field::Reference(_)
                    | Field::CReference(_)
                    | Field::Reaction(0 | 1 | 5 | 7)
            )
        })
    }
    fn commit_edit(&mut self, key: (usize, usize), mut next: Recipe) -> bool {
        self.limited = next.compile().is_none();
        if self.limited {
            return false;
        }
        let Some(current) = self.recipes.get_mut(&key) else {
            return false;
        };
        next.modified = true;
        next.edited = current.edited | current.changed_steps(&next);
        let previous = std::mem::replace(current, next);
        self.range_start = None;
        self.redo.retain(|u| u.0 != key);
        if self.undo.len() == 16 { self.undo.pop_front(); }
        self.undo.push_back(Box::new((key, previous)));
        true
    }

    pub fn adjust(&mut self, key: (usize, usize), up: bool) -> bool {
        let Some(current) = self.recipes.get(&key) else {
            return false;
        };
        let mut next = current.clone();
        let f = focus(&fields(&next), self.cursor);
        let onstage = next.sequence.reaction.active();
        if !adjust_field(&mut next, f, up, onstage) {
            return false;
        }
        if next.sequence == current.sequence
            && next.before == current.before
            && next.kinds == current.kinds
        {
            self.limited = next.compile().is_none();
            return false;
        }
        let mut summary = String::from("Last change: ");
        if let Some(slot) = field_slot(f) {
            let _ = write!(summary, "slot {}: ", slot + 1);
        }
        let _ = write!(
            summary,
            "{} -> {}",
            field_value(current, f),
            field_value(&next, f)
        );
        if !self.commit_edit(key, next) {
            return false;
        }
        self.last_edit = Some(summary);
        self.cursor = self.cursor.min(fields(&self.recipes[&key]).len() - 1);
        true
    }
    pub fn panel(&self, key: (usize, usize), editing: bool) -> super::RecipePanel {
        if editing {
            if let Some(panel) = self.command_panel(key) {
                return panel;
            }
        }
        self.fields_panel(key, editing)
    }

    pub(super) fn step_list(&self, key: (usize, usize)) -> Option<super::RecipePanel> {
        let recipe = self.recipes.get(&key)?;
        let body = (0..usize::from(recipe.sequence.len))
            .map(|i| format!("{:02}  {}", i + 1, action_name(recipe, i)))
            .collect();
        Some(super::RecipePanel {
            body,
            focus: self.focused_field(key).and_then(field_slot),
            ..Default::default()
        })
    }

    pub(super) fn fields_panel(&self, key: (usize, usize), editing: bool) -> super::RecipePanel {
        let Some(r) = self.recipes.get(&key) else {
            return super::RecipePanel::default();
        };
        let fs = fields(r);
        let cursor = self.cursor.min(fs.len() - 1);
        let mut panel = recipe_panel(
            r,
            &fs,
            editing.then_some(fs[cursor]),
            self.limited,
            self.last_edit.as_deref(),
        );
        if editing && self.compact_steps && self.modal.is_none() {
            let mut body = Vec::new();
            let mut rows = Vec::new();
            let mut focus = None;
            for (i, (text, row)) in panel.body.into_iter().zip(panel.rows).enumerate() {
                if matches!(row.field, Some(super::PanelField::Recipe(Field::Kind(_)))) {
                    if panel.focus == Some(i) { focus = Some(body.len()); }
                    body.push(text); rows.push(row);
                }
            }
            panel.body = body; panel.rows = rows; panel.focus = focus;
        }
        panel
    }
}

#[cfg(test)]
#[path = "../../tests/unit/settings_menu_editor.rs"]
mod tests;

#[cfg(test)]
#[path = "../../tests/unit/settings_menu_editor_reaction_editor.rs"]
mod reaction_editor_tests;

#[cfg(test)]
#[path = "../../tests/unit/settings_menu_editor_ledge_position_branch_editor.rs"]
mod ledge_position_branch_editor_tests;
