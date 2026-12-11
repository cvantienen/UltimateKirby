use std::ffi::CString;

/// Punctuation supported by the pinned native menu font.
pub(super) fn portable(character: char) -> char {
    match character {
        '·' | '•' | '–' | '—' => '-',
        '→' | '›' => '>',
        '←' | '‹' => '<',
        _ => character,
    }
}

/// Semantic fragments are built with the snapshot, never in the draw callback.
pub(crate) struct Detail {
    pub(crate) label: Option<CString>,
    pub(crate) value: CString,
    pub(crate) control: bool,
}

fn owned(value: &str) -> CString {
    CString::new(value.chars().map(portable).collect::<String>()).unwrap_or_default()
}

fn chrome(value: &str) -> String {
    value
        .replace(" / ", " · ")
        .replace("Up/Down", "Up · Down")
        .replace("Left/Right", "Left · Right")
        .replace("ZL/ZR", "ZL · ZR")
        .replace("R3/L3", "R3 · L3")
        .replace("B/R3", "B · R3")
        .replace("B/L3", "B · L3")
        .replace("A/R3", "A · R3")
        .replace("A/Left", "A · Left")
        .replace("ON/OFF", "On or off")
        .replace("show/hide", "show or hide")
        .replace("record/pause", "record or pause")
        .replace("actions/timings", "actions and timings")
        .replace("Conditional/spatial", "Conditional · spatial")
        .replace("Roll/spot/air", "Roll, spot dodge, air")
        .replace("grabs/backup", "grabs and backup")
        .replace("Left · Right/A", "Left · Right · A")
        .replace("A / ZL+ZR", "A or ZL+ZR")
        .replace(
            "add / rename / duplicate / delete",
            "add, rename, duplicate, delete",
        )
        .replace("startup/recovery", "startup and recovery")
        .replace("select/change", "select and change")
        .replace("save/discard", "save or discard")
        .replace("older/newer", "older · newer")
        .replace("alphabet / term picker", "alphabet or term picker")
}

fn control_key(value: &str) -> bool {
    let key = value
        .trim()
        .trim_start_matches("Hold ")
        .trim_start_matches("hold ");
    [
        "L",
        "R",
        "A",
        "B",
        "X",
        "Y",
        "ZL",
        "ZR",
        "R3",
        "L3",
        "Up",
        "Down",
        "Left",
        "Right",
        "Minus",
        "Release L",
    ]
    .iter()
    .any(|prefix| {
        key == *prefix
            || key.starts_with(&format!("{prefix} "))
            || key.starts_with(&format!("{prefix}+"))
            || key.starts_with(&format!("{prefix}/"))
    })
}

/// `chrome_line` is false for library names and other source-owned strings.
/// In particular, slashes in file paths and recipe names are never rewritten.
pub(super) fn details(value: &str, chrome_line: bool) -> Vec<Detail> {
    if !chrome_line {
        return vec![Detail {
            label: None,
            value: CString::new(value).unwrap_or_default(),
            control: false,
        }];
    }
    let value = field_source(value);
    value
        .split(" | ")
        .map(|part| {
            let (label, text, control) = match part.split_once(": ") {
                Some((label, text)) if !label.contains("/") || control_key(label) => {
                    (Some(owned(&chrome(label))), text, control_key(label))
                }
                Some(_) => (None, part, false),
                None => (None, part, false),
            };
            let label = label.map(|label| {
                if control {
                    let text = label.to_str().unwrap_or_default();
                    let key = text.trim_start_matches("Hold ").trim_start_matches("hold ");
                    let key = if key.starts_with("L +")
                        || key.starts_with("L+")
                        || key == "Minus"
                        || key.starts_with("Release")
                    {
                        key.to_owned()
                    } else {
                        format!("L + {key}")
                    };
                    owned(&format!("[{key}]"))
                } else {
                    label
                }
            });
            Detail {
                label,
                value: owned(&chrome(text)),
                control,
            }
        })
        .collect()
}

/// Remove only the editor's focus decoration, never punctuation inside values.
pub(super) fn field_source(value: &str) -> &str {
    let value = value.trim();
    match value.strip_prefix('>') {
        Some(value) => {
            let value = value.trim_start();
            value
                .strip_prefix('[')
                .and_then(|v| v.strip_suffix(']'))
                .unwrap_or(value)
        }
        None => value,
    }
}

pub(super) fn form_widget(
    selection: &super::MenuSelection,
    panel: &super::RecipePanel,
    source: &str,
) -> super::PanelWidget {
    use super::PanelWidget;
    let text = field_source(source);
    let has_header = |value: &str| panel.header.iter().any(|h| h == value);
    let action = |label: &str| PanelWidget::Action {
        label: CString::new(label).unwrap_or_default(),
    };
    if selection.managing() && panel.focus.is_some() {
        return action(text);
    }
    if selection.managing() || selection.training_tab_focus {
        return PanelWidget::Text;
    }
    if panel
        .header
        .iter()
        .any(|h| h.ends_with(" | BUTTON COMBINATION"))
    {
        if let Some(label) = text
            .strip_prefix("[x] ")
            .or_else(|| text.strip_prefix("[ ] "))
        {
            return PanelWidget::Toggle {
                label: CString::new(label).unwrap_or_default(),
                enabled: text.starts_with("[x] "),
            };
        }
        return PanelWidget::Text;
    }
    if has_header("STEP TOOLS") {
        return action(text);
    }
    if panel.focus.is_some()
        && (has_header("COPY RECIPE / GENERIC TEMPLATE")
            || panel
                .header
                .iter()
                .any(|h| h.starts_with("CHOOSE ACTION | STEP ")))
    {
        // Only remove the numbered_row prefix; source names can contain any delimiters.
        let text = source
            .trim_start()
            .strip_prefix("> ")
            .unwrap_or(source.trim_start());
        if let Some((number, label)) = text.split_once("  ") {
            if !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()) {
                return action(label);
            }
        }
        return PanelWidget::Text;
    }
    if selection.assist_rule_page() && !selection.recipe_editing {
        return if panel.focus.is_some() && text != "All event sequences configured" {
            action(source)
        } else {
            PanelWidget::Text
        };
    }
    if !selection.recipe_editing {
        return PanelWidget::Text;
    }
    if let Some((number, _)) = text.split_once("  ") {
        if !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()) {
            return action(text);
        }
    }
    if text.contains(" | ") {
        let fields: Option<Vec<_>> = text.split(" | ").map(editor_field).collect();
        return fields.map_or(PanelWidget::Text, |fields| PanelWidget::Field {
            label: c"Step fields".to_owned(),
            value: CString::new(
                fields
                    .into_iter()
                    .map(|(label, value)| format!("{label}: {value}"))
                    .collect::<Vec<_>>()
                    .join("\n"),
            )
            .unwrap_or_default(),
        });
    }
    let Some((label, value)) = text.split_once(": ") else {
        return PanelWidget::Text;
    };
    if label == "Stop if airborne" && matches!(value, "ON" | "OFF") {
        return PanelWidget::Toggle {
            label: CString::new(label).unwrap_or_default(),
            enabled: value == "ON",
        };
    }
    // These labels come from editor field_text, not arbitrary slash-separated text.
    if matches!(
        label,
        "Button activation"
            | "Left stick X reference"
            | "Right stick X reference"
            | "Tap input"
            | "Direction"
            | "My state"
            | "Enemy side"
    ) || label == "Hold input" && matches!(value, "For frames" | "Until manual takeover")
    {
        return PanelWidget::Choice {
            label: CString::new(label).unwrap_or_default(),
            value: CString::new(value).unwrap_or_default(),
        };
    }
    if label == "Buttons" {
        return action(text);
    }
    editor_field(text).map_or(PanelWidget::Text, |(label, value)| PanelWidget::Field {
        label: CString::new(label).unwrap_or_default(),
        value: CString::new(value).unwrap_or_default(),
    })
}

fn editor_field(text: &str) -> Option<(&str, &str)> {
    let (label, value) = text.split_once(": ")?;
    matches!(
        label,
        "Start delay"
            | "Sequence start delay"
            | "Action slots"
            | "Delay before"
            | "Delay"
            | "Right stick X"
            | "Right stick Y"
            | "Right X"
            | "Right Y"
            | "Left X"
            | "Left Y"
            | "Stick X"
            | "Stick Y"
            | "Delay between taps"
            | "Repeat for"
            | "pause length"
            | "Pause"
            | "Hold input for"
            | "Hold input"
            | "maximum wait"
            | "Max wait"
            | "Check wait limit (0 = require now)"
            | "movement duration"
            | "Duration"
            | "Arrival tolerance"
            | "Braking distance"
            | "Movement timeout"
            | "Stick strength"
            | "Stick"
            | "Inward distance from ledge"
            | "Distance / range"
            | "Range"
            | "Distance"
            | "Skip chase within"
            | "Stop gap"
            | "Min X distance"
            | "Max X distance"
            | "Max height difference"
            | "Priority"
            | "Auto reaction"
            | "Mode control"
            | "Buttons"
            | "Direction"
            | "Left stick X reference"
            | "Right stick X reference"
            | "Tap input"
            | "My state"
            | "Enemy side"
            | "Stop if airborne"
            | "Button activation"
    )
    .then_some((label, value))
}

#[cfg(test)]
pub(super) fn contextual_help(
    selection: &super::MenuSelection,
    panel: &super::RecipePanel,
) -> Option<CString> {
    if !selection.appearance.show_help || selection.training_tab_focus || selection.managing() {
        return None;
    }
    let source = if selection.tuning_page {
        panel.header.get(1)
    } else if selection.recipe_editing {
        panel.header.windows(2).find_map(|pair| {
            ["Input schedule:", "Timed parts:", "Conditional timing:"]
                .iter()
                .any(|prefix| pair[0].starts_with(prefix))
                .then_some(&pair[1])
        })
    } else if !selection.appearance_page()
        && !selection.assist_rule_page()
        && panel.focus.is_none()
        && (selection.row.slot().is_none()
            || !panel
                .header
                .iter()
                .any(|h| h.contains("action slots | Full sequence")))
    {
        panel.body.first()
    } else {
        None
    }?;
    let sentence = source
        .split_once(". ")
        .map_or(source.as_str(), |(first, _)| first);
    let mut short: String = sentence.chars().take(110).collect();
    if sentence.chars().count() > 110 {
        short.push_str("...");
    }
    (!short.is_empty())
        .then(|| CString::new(short).ok())
        .flatten()
}

pub(super) fn is_control_line(value: &str) -> bool {
    value.split(" | ").any(|part| {
        part.split_once(':')
            .is_some_and(|(key, _)| control_key(key))
    }) || value.starts_with("Visible menu:")
}
