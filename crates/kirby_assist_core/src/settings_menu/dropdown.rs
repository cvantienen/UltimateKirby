//! One cursor owns both the ordinary action rail and its inline lists.
use super::*;
use crate::fighters::fighter_tuning::*;

pub(super) fn tuning_group(i: usize) -> &'static str {
    match i {
        GRAB_RANGE | GRAB_DODGE_LOOKAHEAD | GRAB_DODGE_PADDING | GRAB_DODGE_HEIGHT
        | AUTO_GRAB_CLOSE => "Grab and dodge",
        SHIELD_WARNING_X..=SHIELD_HOLD | SHIELD_SCAN_Y => "Shield",
        TECH_HALF_WIDTH..=TECH_CEILING_PADDING => "Tech",
        REFLECT_DEFAULT..=REFLECT_HALF_DEPTH => "Reflect",
        COUNTER_STARTUP..=COUNTER_HALF_DEPTH | COUNTER_AIM_AFTER_ACTIVATION => "Counter",
        TILT_TURN_DOWN..=TILT_TURN_UP => "Tilts",
        AUTO_SPACING_ENGAGEMENT_RANGE
        | AUTO_SPACING_ENGAGEMENT_HEIGHT
        | AUTO_SPACING_POKE
        | AUTO_SPACING_AERIAL => "Spacing",
        _ => "Movement",
    }
}

#[derive(Clone, Copy)]
enum Pick {
    Category(Option<&'static str>),
    Setting(usize),
    Fighter(i32),
    Layout(u16, u16, u16),
    Assignment(usize),
    RestoreGroup,
    Cancel,
}

pub(super) struct Dropdown {
    title: &'static str,
    rows: Vec<(String, Pick)>,
}

impl MenuSelection {
    pub fn dropdown_title(&self) -> Option<&'static str> {
        self.dropdown.as_ref().map(|list| list.title)
    }

    pub fn category_name(&self) -> &'static str {
        self.tuning_filter.unwrap_or("All settings")
    }

    pub fn command_labels(&self) -> Vec<String> {
        if let Some(list) = &self.dropdown {
            return list.rows.iter().map(|(name, _)| name.clone()).collect();
        }
        self.workspace_commands()
            .into_iter()
            .map(str::to_owned)
            .collect()
    }

    pub(super) fn modified_settings(&self) -> impl Iterator<Item = usize> + '_ {
        (0..COUNT)
            .filter(|&i| self.setting_available(i) && self.tuning.0[i] != self.saved_tuning.0[i])
    }

    pub(super) fn open_dropdown(&mut self, action: &str, presets: &MenuPresets) -> bool {
        let mut rows = Vec::new();
        let mut cursor = 0;
        let title = match action {
            "Category" => {
                rows.push(("All settings".into(), Pick::Category(None)));
                for i in 0..COUNT {
                    let group = tuning_group(i);
                    if self.setting_available(i) && !rows.iter().any(|(name, _)| name == group) {
                        if self.tuning_filter == Some(group) {
                            cursor = rows.len();
                        }
                        rows.push((group.into(), Pick::Category(Some(group))));
                    }
                }
                "Category"
            }
            "Modified settings" if self.tuning_page => {
                for i in self.modified_settings() {
                    if self.tuning_row == i {
                        cursor = rows.len();
                    }
                    rows.push((LABELS[i].to_owned(), Pick::Setting(i)));
                }
                "Modified settings"
            }
            "Sequence details" => {
                let Some(slot) = self.row.slot() else {
                    return false;
                };
                match self.recipe_snapshot(presets, slot, self.choices[slot as usize]) {
                    Some(seq) if seq.builtin.is_some() => {
                        rows.push(("Built-in binding".into(), Pick::Cancel))
                    }
                    Some(seq) => {
                        let panel = editor::RecipeEditor::preview_panel(seq);
                        rows.extend(panel.body.into_iter().map(|line| (line, Pick::Cancel)));
                    }
                    None => rows.push((
                        self.recipe_input_error(presets)
                            .unwrap_or_else(|| "No sequence".into()),
                        Pick::Cancel,
                    )),
                }
                "Sequence details"
            }
            "Change fighter" if self.browsing_without_fighter => {
                for id in self.recent_fighters.into_iter().flatten() {
                    if let Some(&(_, name)) = self.roster.iter().find(|&&(kind, _)| kind == id) {
                        rows.push((
                            format!("Recent / {}", name.replace('_', " ")),
                            Pick::Fighter(id),
                        ));
                    }
                }
                for &(kind, name) in self.roster {
                    if !self.recent_fighters.contains(&Some(kind)) {
                        rows.push((name.replace('_', " "), Pick::Fighter(kind)));
                    }
                }
                "Fighter"
            }
            "Layout presets" => {
                for (name, w, h, font) in [
                    ("Compact", 620, 480, 15),
                    ("Standard", 680, 560, 17),
                    ("Handheld", 820, 620, 20),
                    ("Wide editor", 1000, 600, 17),
                    ("Large text", 960, 660, 23),
                ] {
                    rows.push((name.to_owned(), Pick::Layout(w, h, font)));
                }
                "Layout"
            }
            "Assignments" => {
                let Some(slot) = self.row.slot() else {
                    return false;
                };
                for (i, name) in self.visible_choice_labels(presets, slot) {
                    if i == self.choices[slot as usize] {
                        cursor = rows.len();
                    }
                    rows.push((name.to_owned(), Pick::Assignment(i)));
                }
                "Assignments"
            }
            "Restore group" => {
                rows.push(("Cancel".into(), Pick::Cancel));
                rows.push((
                    format!("Reset {}", self.category_name()),
                    Pick::RestoreGroup,
                ));
                "Confirm reset"
            }
            _ => return false,
        };
        if rows.is_empty() {
            return false;
        }
        self.dropdown = Some(Dropdown { title, rows });
        self.menu_action_cursor = Some(cursor);
        true
    }

    pub(super) fn action_count(&self) -> usize {
        self.dropdown
            .as_ref()
            .map_or_else(|| self.menu_actions().len(), |list| list.rows.len())
    }

    pub(super) fn choose_dropdown(&mut self, cursor: usize) -> bool {
        let Some(list) = self.dropdown.take() else {
            return false;
        };
        self.menu_action_cursor = None;
        self.hold.reset();
        match list.rows.get(cursor).map(|row| row.1) {
            Some(Pick::Category(group)) => {
                self.tuning_filter = group;
                self.tuning_row = self.tuning_visible_index(0);
            }
            Some(Pick::Setting(i)) if self.tuning_page && self.setting_available(i) => {
                if !self.tuning_visible(i) {
                    self.tuning_filter = Some(tuning_group(i));
                }
                self.tuning_row = i;
            }
            Some(Pick::Fighter(kind)) if self.browsing_without_fighter => {
                self.fighter_request = Some(kind);
            }
            Some(Pick::Layout(width, height, text_size)) => {
                self.previous_appearance = Some(self.appearance);
                self.appearance = Appearance {
                    width,
                    height,
                    text_size,
                    scale: 100,
                    ..self.appearance
                };
                self.appearance_status = Some("Unsaved appearance".into());
            }
            Some(Pick::Assignment(i)) => {
                if let Some(slot) = self.row.slot() {
                    self.choices[slot as usize] = i;
                    self.changed();
                }
            }
            Some(Pick::RestoreGroup) if self.tuning_page => {
                for i in 0..COUNT {
                    if self.tuning_visible(i) {
                        self.tuning.0[i] = None;
                    }
                }
                self.recipes_edited("Defaults restored · unsaved");
                self.changed();
            }
            _ => {}
        }
        self.content_changed();
        true
    }
}
