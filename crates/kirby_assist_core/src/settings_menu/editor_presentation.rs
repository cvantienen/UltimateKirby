//! Maps recipe actions to editable fields and builds the editor's menu panel.
use super::super::{PanelField, PanelWidget, RecipePanel};
use super::*;
use std::borrow::Cow;

// Sequence-wide fields have no step index. Every step field carries one.
macro_rules! step_fields {
    ($($field:ident),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Field {
            Reaction(u8), WhileHeld, GroundOnly, Timeout, SpatialTimeout, Start, Slots,
            $($field(usize)),+
        }

        pub(super) fn field_slot(field: Field) -> Option<usize> {
            match field {
                $(Field::$field(slot) => Some(slot),)+
                _ => None,
            }
        }
    };
}

step_fields! {
    Kind, Before, Duration, Buttons, Reference, CReference, X, Y, CX, CY,
    TapButtons, TapHold, TapGap, ShieldHold, Strength, Tolerance, Brake,
    PositionTimeout, Measure, Distance, Gap, Direction,
}

fn push_action_fields(out: &mut Vec<Field>, action: Action, i: usize) {
    match action {
        Action::Controller { .. } | Action::Input { .. } | Action::OpponentInput { .. } | Action::CStick { .. } => {
            if !matches!(action, Action::CStick { .. }) {
                out.extend([Field::Buttons(i), Field::Reference(i)]);
            }
            if matches!(action, Action::Controller { .. }) {
                out.push(Field::CReference(i));
            }
            if matches!(action, Action::Input { buttons, .. } if buttons != 0) {
                out.push(Field::ShieldHold(i));
            }
            if !matches!(action, Action::Input { frames: 0, .. }) {
                out.push(Field::Duration(i));
            }
            out.extend([Field::X(i), Field::Y(i)]);
            if matches!(action, Action::Controller { .. }) {
                out.extend([Field::CX(i), Field::CY(i)]);
            }
        }
        Action::Tap { .. } => out.extend([
            Field::TapButtons(i),
            Field::TapHold(i),
            Field::TapGap(i),
            Field::Duration(i),
        ]),
        Action::ShieldUntilManual => out.push(Field::ShieldHold(i)),
        Action::Wait(_) | Action::ShieldUntilBlock(_) => out.push(Field::Duration(i)),
        Action::Face(_) => out.push(Field::Direction(i)),
        Action::Chase { .. } | Action::Approach { .. } => {
            out.extend([Field::Strength(i), Field::Duration(i), Field::Gap(i)])
        }
        Action::Walk { direction, .. } => {
            out.extend([Field::Direction(i), Field::Strength(i), Field::Distance(i)]);
            if direction == D::Opponent {
                out.push(Field::Gap(i));
            }
        }
        Action::Run { .. } => out.extend([Field::Direction(i), Field::Distance(i)]),
        Action::LedgePosition { .. } => out.extend([
            Field::Distance(i),
            Field::Strength(i),
            Field::Tolerance(i),
            Field::Brake(i),
            Field::PositionTimeout(i),
        ]),
        Action::Drift { .. } => {
            out.extend([Field::Direction(i), Field::Strength(i), Field::Duration(i)])
        }
        Action::Check { condition, .. } => {
            if condition.has_distance() {
                out.extend([Field::Measure(i), Field::Distance(i)]);
            }
            out.push(Field::Duration(i));
        }
        Action::Range(RangeCheck::Verify(_)) => out.push(Field::Distance(i)),
        _ => {}
    }
}
/// Every focusable field in display order: Start, each slot's fields, then the
/// sequence-level rows. `recipe_panel` renders straight from this list.
pub(super) fn fields(recipe: &Recipe) -> Vec<Field> {
    let mut out = vec![Field::Start];
    for (i, a) in recipe.sequence.actions().iter().enumerate() {
        out.push(Field::Kind(i));
        if *a != Action::Empty || recipe.before[i] > 0 {
            out.push(Field::Before(i));
        }
        push_action_fields(&mut out, *a, i);
    }
    let reaction = &recipe.sequence.reaction;
    if recipe.button_recipe {
        out.push(Field::WhileHeld);
    }
    if reaction.active() {
        out.extend([1, 2].map(Field::Reaction));
    } else {
        out.push(Field::GroundOnly);
    }
    out.push(Field::Timeout);
    if recipe.sequence.actions().iter().any(|a| {
        matches!(
            a,
            Action::Face(_)
                | Action::Walk { .. }
                | Action::Run { .. }
                | Action::Range(RangeCheck::FighterGrabRange)
        )
    }) {
        out.push(Field::SpatialTimeout);
    }
    out.push(Field::Slots);
    out
}
/// Full label and value of a field.
pub(super) fn field_value(recipe: &Recipe, f: Field) -> String {
    field_text(recipe, f, false)
}
/// Label and value of a field. `short` is the compact form used in the slot
/// list: abbreviated labels and `Nf` instead of `N frames`.
fn field_text(recipe: &Recipe, f: Field, short: bool) -> String {
    if let Field::Kind(i) = f { return action_name(recipe, i); }
    let (label, value) = field_parts(recipe, f, short);
    if label.is_empty() { return value; }
    format_field(f, &label, &value)
}

fn format_field(f: Field, label: &str, value: &str) -> String {
    let indent = if matches!(f, Field::Reaction(n) if n != 0) { "    " } else { "" };
    format!("{indent}{label}: {value}")
}

fn field_parts(recipe: &Recipe, f: Field, short: bool) -> (Cow<'static, str>, String) {
    let sequence = &recipe.sequence;
    let action = field_slot(f).map_or(Action::Empty, |i| sequence.actions[i]);
    let unit = if short { "f" } else { " frames" };
    let pick = |full, brief| if short { brief } else { full };
    let percent = |field| scalar(action, field).unwrap_or(0.) * 100.;
    let (label, value) = match f {
        Field::Reaction(0) => ("Auto reaction", sequence.reaction.trigger.auto_name().into()),
        Field::Reaction(1) => ("Max X distance", format!("{:.0}", sequence.reaction.max)),
        Field::Reaction(_) => ("Max height difference", format!("{:.0}", sequence.reaction.height)),
        Field::Timeout => ("Sequence timeout", format!("{}{unit}", sequence.timeout)),
        Field::SpatialTimeout => ("Movement / range timeout", format!("{}{unit}", sequence.spatial_timeout)),
        Field::GroundOnly => ("Stop if airborne", if sequence.ground_only { "ON" } else { "OFF" }.into()),
        Field::WhileHeld => ("Button activation", if sequence.while_held { "Loop while held" } else { "Run once" }.into()),
        Field::Start => ("Sequence start delay", format!("{} frames", sequence.start_delay)),
        Field::Slots => ("Action slots", format!("{} / {MAX_ACTIONS}", sequence.len)),
        Field::Kind(i) => return (Cow::Owned(action_name(recipe, i)), String::new()),
        Field::Before(i) => (pick("Delay before", "Delay"), format!("{}{unit}", recipe.before[i])),
        Field::Buttons(_) => ("Buttons", buttons_text(input_buttons(action).unwrap_or(0), "None (stick only)")),
        Field::Reference(_) | Field::CReference(_) => {
            let right = matches!(f, Field::CReference(_));
            (if right { "Right stick X reference" } else { "Left stick X reference" },
                input_reference(action, right).token().into())
        }
        Field::X(_) | Field::Y(_) | Field::CX(_) | Field::CY(_) => {
            let x = matches!(f, Field::X(_) | Field::CX(_));
            let right = matches!(f, Field::CX(_) | Field::CY(_));
            let label = if right {
                if x { pick("Right stick X", "Right X") } else { pick("Right stick Y", "Right Y") }
            } else if !short {
                if x { "Stick X" } else { "Stick Y" }
            } else if matches!(action, Action::CStick { .. }) {
                if x { "Right X" } else { "Right Y" }
            } else if x { "Left X" } else { "Left Y" };
            (label, format!("{:.0}%", percent(f)))
        }
        Field::ShieldHold(_) => {
            let manual = matches!(action, Action::ShieldUntilManual | Action::Input { frames: 0, .. });
            ("Hold mode", if manual { "Until manual takeover" } else { "For frames" }.into())
        }
        Field::TapButtons(_) => match action {
            Action::Tap { buttons, stick, .. } => ("Tap input", tap_input_index(buttons, stick)
                .map_or("Saved input (not in picker)", |index| TAP_BUTTONS[index].2).into()),
            _ => return (Cow::Borrowed(""), String::new()),
        },
        Field::TapHold(_) => match action {
            Action::Tap { hold, .. } => ("Hold each tap", format!("{hold}{unit}")),
            _ => return (Cow::Borrowed(""), String::new()),
        },
        Field::TapGap(_) => match action {
            Action::Tap { hold, gap, .. } => ("Delay between taps",
                format!("{gap}{unit} (every {}f)", u16::from(hold) + u16::from(gap))),
            _ => return (Cow::Borrowed(""), String::new()),
        },
        Field::Duration(_) => match action {
            Action::Tap { frames, .. } => ("Repeat for", format!("{frames}{unit}")),
            _ => {
                let label = match action {
                    Action::Wait(_) => pick("pause length", "Pause"),
                    Action::Input { .. } | Action::OpponentInput { .. }
                    | Action::Controller { .. } | Action::CStick { .. } => pick("Hold input for", "Hold input"),
                    Action::ShieldUntilBlock(_) => pick("maximum wait", "Max wait"),
                    Action::Check { .. } => "Check wait limit (0 = require now)",
                    _ => pick("movement duration", "Duration"),
                };
                (label, format!("{}{unit}", frames(action).unwrap_or(0)))
            }
        },
        Field::Tolerance(_) => ("Arrival tolerance", format!("{:.1} units", scalar(action, f).unwrap_or(0.))),
        Field::Brake(_) => ("Braking distance", format!("{:.1} units (0 = off)", scalar(action, f).unwrap_or(0.))),
        Field::PositionTimeout(_) => {
            let frames = match action { Action::LedgePosition { frames, .. } => frames, _ => 0 };
            ("Movement timeout", format!("{frames}{unit}"))
        }
        Field::Strength(_) => (pick("Stick strength", "Stick"), format!("{:.0}%", percent(f))),
        Field::Measure(_) => match action {
            Action::Check { condition, .. } => ("Measure", distance_measure(condition).into()),
            _ => return (Cow::Borrowed(""), String::new()),
        },
        Field::Distance(_) => {
            let label = match action {
                Action::LedgePosition { .. } => "Inward distance from ledge",
                Action::Range(_) => "Max X distance",
                Action::Check { condition, .. } if condition.is_max_distance() => "Max distance",
                Action::Check { .. } => "Min distance",
                _ => pick("Distance / range", "Distance"),
            };
            (label, format!("{:.1}", scalar(action, f).unwrap_or(0.)))
        }
        Field::Gap(_) => {
            let gap = match action { Action::Walk { min_gap, .. } => min_gap, _ => scalar(action, f) };
            ("Stop gap", gap.map_or_else(|| "Off".into(), |v| format!("{v} units")))
        }
        Field::Direction(_) => {
            ("Direction", action.direction().unwrap_or(D::Opponent).label().into())
        }
    };
    (Cow::Borrowed(label), value)
}

fn field_row(recipe: &Recipe, field: Field, short: bool) -> (String, PanelWidget) {
    let (label, value) = field_parts(recipe, field, short);
    let text = if matches!(field, Field::Kind(_)) || label.is_empty() {
        label.to_string()
    } else {
        format_field(field, &label, &value)
    };
    let widget = match field {
        Field::GroundOnly => PanelWidget::Toggle { label: label.into_owned(), enabled: recipe.sequence.ground_only },
        Field::Buttons(_) | Field::Kind(_) => PanelWidget::Action { label: text.clone() },
        Field::WhileHeld | Field::Reference(_) | Field::CReference(_) | Field::TapButtons(_)
        | Field::Measure(_) | Field::Direction(_) | Field::ShieldHold(_) | Field::Reaction(0)
            => PanelWidget::Choice { label: label.into_owned(), value },
        _ => PanelWidget::Field { label: label.into_owned(), value },
    };
    (text, widget)
}

// Nominal input time only; conditional actions may finish early or wait.
pub(super) fn scheduled_frames(action: Action) -> Option<u32> {
    match action {
        Action::Input { frames: 0, .. } => None,
        Action::Empty
        | Action::Range(RangeCheck::Ignore)
        | Action::Check { wait: 0, .. }
        | Action::IfFacingLedge { .. }
        | Action::IfFacingOpponent { .. }
        | Action::ElseFacing
        | Action::EndFacing => Some(0),
        Action::Wait(frames) | Action::Drift { frames, .. } => Some(u32::from(frames)),
        _ => action.literal_input().map(|(_, _, _, frames)| u32::from(frames)),
    }
}
pub(super) fn schedule_summary(recipe: &Recipe) -> (u32, bool) {
    recipe.sequence.actions().iter().enumerate().fold(
        (u32::from(recipe.sequence.start_delay), false),
        |(total, variable), (i, action)| {
            let frames = scheduled_frames(*action);
            (total + u32::from(recipe.before[i]) + frames.unwrap_or(0), variable || frames.is_none())
        },
    )
}
/// ` | F<n>` style timing suffix; `None` duration means a check of unknown length.
fn frame_label(start: u32, duration: Option<u32>, after_check: bool) -> String {
    let first = start + 1;
    if after_check {
        format!(" | F{first}+ after checks")
    } else {
        match duration {
            None => format!(" | F{first} check"),
            Some(n) if n > 1 => format!(" | F{first}-{}", start + n),
            _ => format!(" | F{first}"),
        }
    }
}

/// How a panel row looks when plain and when focused.
fn push_field(panel: &mut RecipePanel, recipe: &Recipe, field: Field, selected: Option<Field>) {
    let short = field_slot(field).is_some();
    let (text, widget) = if field == Field::Start {
        let value = format!("{} frames", recipe.sequence.start_delay);
        (format!("Start delay: {value}"), PanelWidget::Field { label: "Start delay".into(), value })
    } else {
        field_row(recipe, field, short)
    };
    let text = match (selected == Some(field), short) {
        (true, _) => {
            panel.focus = Some(panel.body.len());
            let prefix = if short { ">   " } else { "> " };
            format!("{prefix}[{text}]")
        }
        (false, true) => format!("    {text}"),
        (false, false) => text,
    };
    panel.push_field(text, Some(PanelField::Recipe(field)), widget);
}

fn timing_summary(recipe: &Recipe, branched: bool) -> String {
    let (scheduled, variable) = schedule_summary(recipe);
    if branched {
        "Conditional timing: only the matching facing block runs".into()
    } else if variable {
        format!("Timed parts: {scheduled}f + variable checks")
    } else if scheduled >= u32::from(recipe.sequence.timeout) {
        format!("Input schedule: {scheduled}f | timeout {}f", recipe.sequence.timeout)
    } else {
        format!("Input schedule: {scheduled}f | done F{}", scheduled + 1)
    }
}

/// A preview shows the full recipe. Editing shows only the step list or the focused form.
pub(super) fn recipe_panel(
    recipe: &Recipe,
    fs: &[Field],
    selected: Option<Field>,
    compact: bool,
) -> RecipePanel {
    let mut panel = RecipePanel::default();
    panel.header.push(match selected {
        None => format!("{} action slots | Full sequence", recipe.sequence.len),
        Some(field) => field_slot(field).map_or_else(
            || "SEQUENCE | Settings".into(),
            |i| {
                format!(
                    "STEP {} / {} | {}",
                    i + 1,
                    recipe.sequence.len,
                    action_name(recipe, i)
                )
            },
        ),
    });
    let branched = recipe.sequence.actions().iter().any(|a| {
        matches!(
            a,
            Action::IfFacingLedge { .. } | Action::IfFacingOpponent { .. }
        )
    });
    panel.header.push(timing_summary(recipe, branched));
    let selected_slot = selected.and_then(field_slot);
    let settings = !compact && selected_slot.is_none();

    if settings {
        push_field(&mut panel, recipe, Field::Start, selected);
    }
    let mut frame_cursor = u32::from(recipe.sequence.start_delay);
    let mut after_check = false;
    // Start precedes the step groups; sequence settings form the final group.
    for group in fs[1..].chunk_by(|a, b| field_slot(*a) == field_slot(*b)) {
        let Field::Kind(i) = group[0] else {
            if settings {
                for &field in group {
                    if field == Field::Reaction(1) && recipe.sequence.reaction.trigger.simple().is_some() {
                        // Fixed triggers are displayed but never focused.
                        push_field(&mut panel, recipe, Field::Reaction(0), None);
                    }
                    push_field(&mut panel, recipe, field, selected);
                }
            }
            break;
        };
        let action = recipe.sequence.actions[i];
        let delay = u32::from(recipe.before[i]);
        let before_start = frame_cursor;
        frame_cursor += delay;
        let duration = scheduled_frames(action);
        let start = frame_cursor;
        let variable = after_check;
        frame_cursor += duration.unwrap_or(0);
        after_check |= duration.is_none();
        if !compact && selected.is_some() && selected_slot != Some(i) {
            continue;
        }
        let name: Cow<str> = match (action == Action::Empty, delay > 0) {
            (false, _) => action_name(recipe, i).into(),
            (true, true) => "Delay only".into(),
            (true, false) => "Empty (unused)".into(),
        };
        let timing = if branched {
            duration.map_or_else(
                || " | Conditional/spatial".into(),
                |frames| format!(" | {frames}f when reached"),
            )
        } else if action != Action::Empty {
            frame_label(start, duration, variable)
        } else if delay > 0 {
            frame_label(before_start, Some(delay), variable)
        } else {
            String::new()
        };
        let edited = if recipe.edited & (1 << i) != 0 { " *" } else { "" };
        let label = format!("{:02}  {name}{edited}{timing}", i + 1);
        let field = Field::Kind(i);
        let text = if selected == Some(field) {
            panel.focus = Some(panel.body.len());
            format!("> {label}")
        } else {
            label.clone()
        };
        panel.push_field(text, Some(PanelField::Recipe(field)), PanelWidget::Action { label });
        if compact { continue; }
        let mut step_fields = group[1..].iter().copied();
        if selected.is_some() {
            for field in step_fields {
                push_field(&mut panel, recipe, field, selected);
            }
        } else if let Some(first) = step_fields.next() {
            let mut collapsed = field_text(recipe, first, true);
            for field in step_fields {
                collapsed.push_str(" | ");
                collapsed.push_str(&field_text(recipe, field, true));
            }
            panel.push_body(format!("    {collapsed}"), PanelWidget::Field {
                label: "Step fields".into(), value: collapsed.replace(" | ", "\n"),
            });
        }
    }
    if recipe.sequence.actions().iter().any(|a| matches!(a, Action::Check { .. })) {
        panel.footer.push("Check: true continues; false waits up to its limit, then ends the recipe.".into());
    }
    panel
}

impl RecipeEditor {
    pub(in crate::settings_menu) fn step_list(&self, key: (usize, usize)) -> Option<RecipePanel> {
        let recipe = self.recipes.get(&key)?;
        let mut body: Vec<_> = (0..usize::from(recipe.sequence.len))
            .map(|i| {
                let delay = recipe.before[i];
                let action = recipe.sequence.actions[i];
                let mut line = format!("{:02}  ", i + 1);
                if delay > 0 {
                    let _ = write!(line, "Wait {delay}f");
                    if action != Action::Empty { line.push_str(" + "); }
                }
                if action != Action::Empty || delay == 0 {
                    line.push_str(&action_name(recipe, i));
                }
                if recipe.edited & (1 << i) != 0 { line.push_str(" *"); }
                line
            })
            .collect();
        let focus = self.picker_slot().or_else(|| self.focused_field(key).and_then(field_slot));
        if focus == Some(body.len()) {
            body.push(format!("{:02}  Add step", body.len() + 1));
        }
        Some(RecipePanel { body, focus, ..Default::default() })
    }

    pub(in crate::settings_menu) fn fields_panel(&self, key: (usize, usize), editing: bool) -> RecipePanel {
        let Some(recipe) = self.recipes.get(&key) else {
            return RecipePanel::default();
        };
        let fs = fields(recipe);
        let selected = editing.then(|| focus(&fs, self.cursor));
        let mut panel = recipe_panel(recipe, &fs, selected, editing && self.compact_steps);
        if let Some(last) = &self.last_edit {
            panel.footer.push(last.clone());
        }
        if self.limited {
            panel.footer.push("Step limit (32): remove an action or delay before adding more.".into());
        }
        panel
    }
}
