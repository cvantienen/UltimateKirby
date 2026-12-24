//! One cursor owns both the ordinary action rail and its inline lists.
use super::*;
use crate::config::fighter::*;

#[derive(Clone, Copy)]
enum Pick {
    Setting(usize),
    Fighter(i32),
    Controller(u8),
    Assignment(usize),
    RestoreSection(usize),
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

    pub fn command_labels(&self) -> Vec<String> {
        if let Some(list) = &self.dropdown {
            return list.rows.iter().map(|(name, _)| name.clone()).collect();
        }
        self.workspace_commands().into_iter().map(str::to_owned).collect()
    }

    pub(super) fn modified_settings(&self) -> impl Iterator<Item = usize> + '_ {
        (0..COUNT).filter(|&i| self.tuning_visible(i) && self.tuning.0[i] != self.saved_tuning.0[i])
    }

    pub(super) fn open_dropdown(&mut self, action: &str, presets: &MenuPresets) -> bool {
        let mut rows = Vec::new();
        let mut cursor = 0;
        let title = match action {
            "Modified settings" if self.tuning_page => {
                for i in self.modified_settings() {
                    if self.tuning_row == i {
                        cursor = rows.len();
                    }
                    let saved = self.setting_value(&self.saved_tuning, i);
                    let current = self.resolved_tuning_value(i);
                    let state = if self.tuning.0[i].is_none() { " (base)" } else { "" };
                    rows.push((format!("{}: {saved} -> {current}{state}", LABELS[i]), Pick::Setting(i)));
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
                        self.recipe_input_error(presets).unwrap_or_else(|| "No sequence".into()),
                        Pick::Cancel,
                    )),
                }
                "Sequence details"
            }
            "Controller" if self.tcp_page() => {
                for player in 0..8 {
                    if self.connected_players & (1 << player) == 0 { continue; }
                    let label = if self.active_player == player {
                        cursor = rows.len();
                        format!("P{} - active", player + 1)
                    } else {
                        format!("P{}", player + 1)
                    };
                    rows.push((label, Pick::Controller(player)));
                }
                "Controller"
            }
            "Change fighter" if self.browsing_without_fighter => {
                for id in self.recent_fighters.into_iter().flatten() {
                    if let Some(&(_, name)) = self.roster.iter().find(|&&(kind, _)| kind == id) {
                        rows.push((format!("Recent / {}", name.replace('_', " ")), Pick::Fighter(id)));
                    }
                }
                for &(kind, name) in self.roster {
                    if !self.recent_fighters.contains(&Some(kind)) {
                        rows.push((name.replace('_', " "), Pick::Fighter(kind)));
                    }
                }
                "Fighter"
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
            "Restore section" if self.tuning_page => {
                let Some(section) = self.selected_tuning_section() else { return false; };
                rows.push(("Cancel".into(), Pick::Cancel));
                rows.push((
                    format!("Reset {}", Self::TUNING_SECTIONS[section]),
                    Pick::RestoreSection(section),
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
        self.dropdown.as_ref().map_or_else(|| self.menu_actions().len(), |list| list.rows.len())
    }

    pub(super) fn choose_dropdown(&mut self, cursor: usize) -> bool {
        let Some(list) = self.dropdown.take() else {
            return false;
        };
        self.menu_action_cursor = None;
        self.hold.reset();
        match list.rows.get(cursor).map(|row| row.1) {
            Some(Pick::Setting(i)) if self.tuning_page && self.tuning_visible(i) => {
                self.tuning_expanded |= 1 << Self::tuning_section_index(i);
                self.tuning_row = i;
            }
            Some(Pick::Controller(player)) if self.tcp_page()
                && self.connected_players & (1 << player) != 0 && player != self.active_player => {
                self.player_request = Some(player);
            }
            Some(Pick::Fighter(kind)) if self.browsing_without_fighter => {
                self.fighter_request = Some(kind);
            }
            Some(Pick::Assignment(i)) => {
                if let Some(slot) = self.row.slot() {
                    self.choices[slot as usize] = i;
                    self.changed();
                }
            }
            Some(Pick::RestoreSection(section)) if self.tuning_page => {
                for i in Tuning::section_rows(section) {
                    if self.tuning_visible(i) {
                        self.tuning.0[i] = None;
                    }
                }
                self.tuning_edited();
                self.changed();
            }
            _ => {}
        }
        self.content_changed();
        true
    }
}
