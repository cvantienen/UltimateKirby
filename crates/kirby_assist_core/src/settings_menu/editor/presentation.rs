//! Maps recipe actions to editable fields and builds the editor's menu panel.
use super::super::RecipePanel;
use super::*;
use std::borrow::Cow;

/// Available `Field` choices for the Smash assistance menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Reaction(u8),
    WhileHeld,
    GroundOnly,
    Timeout,
    SpatialTimeout,
    TapButtons(usize),
    TapHold(usize),
    TapGap(usize),
    ShieldHold(usize),
    Start,
    Slots,
    Kind(usize),
    Before(usize),
    Duration(usize),
    Buttons(usize),
    Reference(usize),
    CReference(usize),
    CX(usize),
    CY(usize),
    X(usize),
    Y(usize),
    Strength(usize),
    Tolerance(usize),
    Brake(usize),
    PositionTimeout(usize),
    Measure(usize),
    Distance(usize),
    Gap(usize),
    Direction(usize),
}
/// Adds the action fields.
fn push_action_fields(out: &mut Vec<Field>, action: Action, i: usize) {
    match action {
        Action::Controller { .. } => out.extend([
            Field::Buttons(i),
            Field::Reference(i),
            Field::CReference(i),
            Field::Duration(i),
            Field::X(i),
            Field::Y(i),
            Field::CX(i),
            Field::CY(i),
        ]),
        Action::Input {
            buttons, frames, ..
        } => {
            out.extend([Field::Buttons(i), Field::Reference(i)]);
            if buttons != 0 {
                out.push(Field::ShieldHold(i));
            }
            if frames != 0 {
                out.push(Field::Duration(i));
            }
            out.extend([Field::X(i), Field::Y(i)]);
        }
        Action::OpponentInput { .. } => out.extend([
            Field::Buttons(i),
            Field::Reference(i),
            Field::Duration(i),
            Field::X(i),
            Field::Y(i),
        ]),
        Action::CStick { .. } => out.extend([Field::Duration(i), Field::X(i), Field::Y(i)]),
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
pub(super) fn fields(r: &Recipe) -> Vec<Field> {
    let mut out = vec![Field::Start];
    for (i, a) in r.sequence.actions().iter().enumerate() {
        out.push(Field::Kind(i));
        if *a != Action::Empty || r.before[i] > 0 {
            out.push(Field::Before(i));
        }
        push_action_fields(&mut out, *a, i);
    }
    let reaction = &r.sequence.reaction;
    if r.button_recipe {
        out.push(Field::WhileHeld);
    }
    if reaction.active() {
        out.extend([1, 2].map(Field::Reaction));
    } else {
        out.push(Field::GroundOnly);
    }
    out.push(Field::Timeout);
    if r.sequence.actions().iter().any(|a| {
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
/// Gets field slot if it is available.
pub(super) fn field_slot(f: Field) -> Option<usize> {
    match f {
        Field::Start
        | Field::Timeout
        | Field::SpatialTimeout
        | Field::Slots
        | Field::WhileHeld
        | Field::GroundOnly
        | Field::Reaction(_) => None,
        Field::Buttons(i)
        | Field::Reference(i)
        | Field::CReference(i)
        | Field::CX(i)
        | Field::CY(i)
        | Field::ShieldHold(i)
        | Field::TapButtons(i)
        | Field::TapHold(i)
        | Field::TapGap(i)
        | Field::Kind(i)
        | Field::Before(i)
        | Field::Duration(i)
        | Field::X(i)
        | Field::Y(i)
        | Field::Strength(i)
        | Field::Tolerance(i)
        | Field::Brake(i)
        | Field::PositionTimeout(i)
        | Field::Measure(i)
        | Field::Distance(i)
        | Field::Gap(i)
        | Field::Direction(i) => Some(i),
    }
}
/// Full label and value of a field.
pub(super) fn field_value(r: &Recipe, f: Field) -> String {
    field_text(r, f, false)
}
/// Label and value of a field. `short` is the compact form used in the slot
/// list: abbreviated labels and `Nf` instead of `N frames`.
fn field_text(r: &Recipe, f: Field, short: bool) -> String {
    if let Field::Kind(i) = f { return action_name(r, i); }
    let (label, value) = field_parts(r, f, short);
    if label.is_empty() { return value; }
    format_field(f, &label, &value)
}

fn format_field(f: Field, label: &str, value: &str) -> String {
    let indent = if matches!(f, Field::Reaction(n) if n != 0) { "    " } else { "" };
    format!("{indent}{label}: {value}")
}

fn field_parts(r: &Recipe, f: Field, short: bool) -> (Cow<'static, str>, String) {
    let sequence = &r.sequence;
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
        Field::Kind(i) => return (Cow::Owned(action_name(r, i)), String::new()),
        Field::Before(i) => (pick("Delay before", "Delay"), format!("{}{unit}", r.before[i])),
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
            Action::Tap { buttons, stick, .. } => ("Tap input", TAP_BUTTONS.iter()
                .find(|(mask, axes, _)| *mask == buttons && *axes == stick)
                .map_or("Saved input (not in picker)", |(_, _, name)| *name).into()),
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
            let mut action = action;
            ("Direction", direction_mut(&mut action).map_or(D::Opponent, |d| *d).label().into())
        }
    };
    (Cow::Borrowed(label), value)
}

fn field_row(r: &Recipe, field: Field, short: bool) -> (String, super::super::PanelWidget) {
    use super::super::PanelWidget;
    let (label, value) = field_parts(r, field, short);
    let text = if matches!(field, Field::Kind(_)) || label.is_empty() {
        label.to_string()
    } else {
        format_field(field, &label, &value)
    };
    let widget = match field {
        Field::GroundOnly => PanelWidget::Toggle { label: label.into_owned(), enabled: r.sequence.ground_only },
        Field::Buttons(_) | Field::Kind(_) => PanelWidget::Action { label: text.clone() },
        Field::WhileHeld | Field::Reference(_) | Field::CReference(_) | Field::TapButtons(_)
        | Field::Measure(_) | Field::Direction(_) | Field::ShieldHold(_) | Field::Reaction(0)
            => PanelWidget::Choice { label: label.into_owned(), value },
        _ => PanelWidget::Field { label: label.into_owned(), value },
    };
    (text, widget)
}

// Nominal input time only; conditional actions may finish early or wait.
/// Gets scheduled frames if it is available.
pub(super) fn scheduled_frames(action: Action) -> Option<u32> {
    match action {
        Action::Tap { frames, .. } => Some(u32::from(frames)),
        Action::Input { frames: 0, .. } => None,
        Action::Empty
        | Action::Range(RangeCheck::Ignore)
        | Action::Check { wait: 0, .. }
        | Action::IfFacingLedge { .. }
        | Action::IfFacingOpponent { .. }
        | Action::ElseFacing
        | Action::EndFacing => Some(0),
        Action::Input { frames, .. }
        | Action::OpponentInput { frames, .. }
        | Action::Controller { frames, .. }
        | Action::CStick { frames, .. }
        | Action::Wait(frames)
        | Action::Drift { frames, .. } => Some(u32::from(frames)),
        _ => None,
    }
}
/// Gets the schedule summary result.
pub(super) fn schedule_summary(r: &Recipe) -> (u32, bool) {
    r.sequence.actions().iter().enumerate().fold(
        (u32::from(r.sequence.start_delay), false),
        |(total, variable), (i, action)| {
            let frames = scheduled_frames(*action);
            (
                total + u32::from(r.before[i]) + frames.unwrap_or(0),
                variable || frames.is_none(),
            )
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
#[derive(Clone, Copy)]
struct Row {
    plain: &'static str,
    focused: &'static str,
    bracket: bool,
}
/// `FIELD_ROW` is a configuration value used by the Smash runtime.
const FIELD_ROW: Row = Row {
    plain: "",
    focused: "> ",
    bracket: true,
};
/// `TITLE_ROW` is a configuration value used by the Smash runtime.
const TITLE_ROW: Row = Row {
    plain: "",
    focused: "> ",
    bracket: false,
};
/// `SETTING_ROW` is a configuration value used by the Smash runtime.
const SETTING_ROW: Row = Row {
    plain: "    ",
    focused: ">   ",
    bracket: true,
};
/// Adds the row.
fn push_row(
    panel: &mut RecipePanel,
    focused: bool,
    row: Row,
    text: impl std::fmt::Display,
    field: Field,
    widget: super::super::PanelWidget,
) {
    let text = match (focused, row.bracket) {
        (true, true) => format!("{}[{text}]", row.focused),
        (true, false) => format!("{}{text}", row.focused),
        (false, _) => format!("{}{text}", row.plain),
    };
    if focused {
        panel.focus = Some(panel.body.len());
    }
    panel.push_field(text, Some(super::super::PanelField::Recipe(field)), widget);
}

/// Gets the timing summary result.
fn timing_summary(r: &Recipe, branched: bool) -> String {
    let (scheduled, variable) = schedule_summary(r);
    if branched {
        "Conditional timing: only the matching facing block runs".into()
    } else if variable {
        format!("Timed parts: {scheduled}f + variable checks")
    } else if scheduled >= u32::from(r.sequence.timeout) {
        format!(
            "Input schedule: {scheduled}f | timeout {}f",
            r.sequence.timeout
        )
    } else {
        format!("Input schedule: {scheduled}f | done F{}", scheduled + 1)
    }
}

/// Renders every field in `fs` (from `fields(r)`); `selected` marks the focused one.
pub(super) fn recipe_panel(
    r: &Recipe,
    fs: &[Field],
    selected: Option<Field>,
    limited: bool,
    last: Option<&str>,
) -> RecipePanel {
    let mut panel = RecipePanel::default();
    panel.header.push(match selected {
        None => format!("{} action slots | Full sequence", r.sequence.len),
        Some(field) => field_slot(field).map_or_else(
            || "SEQUENCE | Settings".into(),
            |i| {
                format!(
                    "STEP {} / {} | {}",
                    i + 1,
                    r.sequence.len,
                    action_name(r, i)
                )
            },
        ),
    });
    let branched = r.sequence.actions().iter().any(|a| {
        matches!(
            a,
            Action::IfFacingLedge { .. } | Action::IfFacingOpponent { .. }
        )
    });
    panel.header.push(timing_summary(r, branched));
    let is_selected = |f: Field| selected == Some(f);
    let mut rest = fs.iter().copied().peekable();
    rest.next_if_eq(&Field::Start);
    push_row(
        &mut panel,
        is_selected(Field::Start),
        FIELD_ROW,
        format_args!("Start delay: {} frames", r.sequence.start_delay),
        Field::Start,
        super::super::PanelWidget::Field {
            label: "Start delay".into(),
            value: format!("{} frames", r.sequence.start_delay),
        },
    );
    let mut frame_cursor = u32::from(r.sequence.start_delay);
    let mut after_check = false;
    for i in 0..usize::from(r.sequence.len) {
        let action = r.sequence.actions[i];
        let delay = u32::from(r.before[i]);
        let name: Cow<str> = match (action == Action::Empty, delay > 0) {
            (false, _) => action_name(r, i).into(),
            (true, true) => "Delay only".into(),
            (true, false) => "Empty (unused)".into(),
        };
        let before_start = frame_cursor;
        frame_cursor += delay;
        let duration = scheduled_frames(action);
        let timing = if branched {
            duration.map_or_else(
                || " | Conditional/spatial".into(),
                |frames| format!(" | {frames}f when reached"),
            )
        } else if action != Action::Empty {
            frame_label(frame_cursor, duration, after_check)
        } else if delay > 0 {
            frame_label(before_start, Some(delay), after_check)
        } else {
            String::new()
        };
        frame_cursor += duration.unwrap_or(0);
        after_check |= duration.is_none();
        push_row(
            &mut panel,
            is_selected(Field::Kind(i)),
            TITLE_ROW,
            format_args!(
                "{:02}  {name}{}{timing}",
                i + 1,
                if r.edited & (1 << i) != 0 { " *" } else { "" }
            ),
            Field::Kind(i),
            super::super::PanelWidget::Action {
                label: format!(
                    "{:02}  {name}{}{timing}",
                    i + 1,
                    if r.edited & (1 << i) != 0 { " *" } else { "" }
                ),
            },
        );
        let expanded = selected.and_then(field_slot) == Some(i);
        let mut collapsed = String::new();
        while let Some(f) = rest.next_if(|f| field_slot(*f) == Some(i)) {
            if matches!(f, Field::Kind(_)) {
                continue;
            }
            if !expanded && selected.is_some() {
                continue;
            }
            if expanded {
                let (text, widget) = field_row(r, f, true);
                push_row(&mut panel, is_selected(f), SETTING_ROW, text, f, widget);
            } else {
                if !collapsed.is_empty() {
                    collapsed.push_str(" | ");
                }
                collapsed.push_str(&field_text(r, f, true));
            }
        }
        if !collapsed.is_empty() {
            panel.push_body(
                format!("    {collapsed}"),
                super::super::PanelWidget::Field {
                    label: "Step fields".into(),
                    value: collapsed.replace(" | ", "\n"),
                },
            );
        }
    }
    let simple_event = r.sequence.reaction.trigger.simple().is_some();
    for f in rest {
        if simple_event && f == Field::Reaction(1) {
            // The trigger of a simple event is fixed, so it is shown but never focused.
            let (text, widget) = field_row(r, Field::Reaction(0), false);
            panel.push_field(
                text,
                Some(super::super::PanelField::Recipe(Field::Reaction(0))),
                widget,
            );
        }
        let (text, widget) = field_row(r, f, false);
        push_row(&mut panel, is_selected(f), FIELD_ROW, text, f, widget);
    }
    if r.sequence
        .actions()
        .iter()
        .any(|a| matches!(a, Action::Check { .. }))
    {
        panel.footer.push(
            "Check: true continues; false waits up to its limit, then ends the recipe.".into(),
        );
    }
    if let Some(last) = last {
        panel.footer.push(last.into());
    }
    if limited {
        panel
            .footer
            .push("Step limit (32): remove an action or delay before adding more.".into());
    }
    panel
}

impl RecipeEditor {
    pub(in crate::settings_menu) fn step_list(&self, key: (usize, usize)) -> Option<RecipePanel> {
        let recipe = self.recipes.get(&key)?;
        let body = (0..usize::from(recipe.sequence.len))
            .map(|i| format!("{:02}  {}{}", i + 1, action_name(recipe, i),
                if recipe.edited & (1 << i) != 0 { " *" } else { "" }))
            .collect();
        Some(RecipePanel {
            body,
            focus: self.focused_field(key).and_then(field_slot),
            ..Default::default()
        })
    }

    pub(in crate::settings_menu) fn fields_panel(&self, key: (usize, usize), editing: bool) -> RecipePanel {
        let Some(r) = self.recipes.get(&key) else {
            return RecipePanel::default();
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
        if editing {
            let selected_slot = field_slot(fs[cursor]);
            let mut body = Vec::new();
            let mut rows = Vec::new();
            let mut focus = None;
            for (i, (text, row)) in panel.body.into_iter().zip(panel.rows).enumerate() {
                let Some(super::super::PanelField::Recipe(field)) = row.field else { continue; };
                let visible = if self.compact_steps {
                    matches!(field, Field::Kind(_))
                } else {
                    field_slot(field) == selected_slot
                };
                if visible {
                    if panel.focus == Some(i) { focus = Some(body.len()); }
                    body.push(text);
                    rows.push(row);
                }
            }
            panel.body = body;
            panel.rows = rows;
            panel.focus = focus;
        }
        panel
    }
}
