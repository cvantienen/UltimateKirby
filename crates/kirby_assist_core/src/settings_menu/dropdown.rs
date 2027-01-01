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
    ResetValue(usize),
    ResetAll,
    ResetAppearance,
    RevertSteps((usize, usize)),
    Page(u8),
    Command(&'static str),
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
            "Pages" => {
                cursor = Self::page_position(self.current_page());
                for page in Self::PAGE_ORDER {
                    rows.push((Self::TRAINING_CATEGORIES[page as usize].into(), Pick::Page(page)));
                }
                "Pages"
            }
            "Navigate" | "Edit steps" | "History" | "Clipboard" | "Sequence" | "Rule"
                if self.recipe_editing && !self.managing() && !self.editor_command_active() => {
                let mut members = self.available_actions().into_iter().filter_map(|name| {
                    Self::action_group(name).filter(|&group| group == action).map(|group| (group, name))
                }).peekable();
                let Some(&(title, _)) = members.peek() else { return false };
                for (_, name) in members {
                    rows.push((self.action_label(name).into(), Pick::Command(name)));
                }
                title
            }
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
            "Controller" if self.appearance_page() => {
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
                let pinned = |kind: i32| self.favorite_fighters & Self::fighter_bit(kind) != 0;
                for &(kind, name) in self.roster {
                    if pinned(kind) {
                        rows.push((format!("Favorite / {}", name.replace('_', " ")), Pick::Fighter(kind)));
                    }
                }
                for id in self.recent_fighters.into_iter().flatten().filter(|&id| !pinned(id)) {
                    if let Some(&(_, name)) = self.roster.iter().find(|&&(kind, _)| kind == id) {
                        rows.push((format!("Recent / {}", name.replace('_', " ")), Pick::Fighter(id)));
                    }
                }
                for &(kind, name) in self.roster {
                    if !pinned(kind) && !self.recent_fighters.contains(&Some(kind)) {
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
            "Restore selected setting" if self.tuning_page && self.tuning_row < COUNT
                && self.tuning_visible(self.tuning_row) => {
                rows.push(("Cancel".into(), Pick::Cancel));
                rows.push((format!("Reset {}", LABELS[self.tuning_row]), Pick::ResetValue(self.tuning_row)));
                "Confirm reset"
            }
            "Restore saved settings" if self.tuning_page => {
                rows.push(("Cancel".into(), Pick::Cancel));
                rows.push(("Revert all fighter settings".into(), Pick::ResetAll));
                "Confirm reset"
            }
            "Restore appearance defaults" if self.appearance_page() => {
                rows.push(("Cancel".into(), Pick::Cancel));
                rows.push(("Reset appearance".into(), Pick::ResetAppearance));
                "Confirm reset"
            }
            "Revert steps" if self.recipe_editing => {
                let Some(slot) = self.row.slot() else { return false };
                let key = (slot as usize, self.choices[slot as usize]);
                rows.push(("Cancel".into(), Pick::Cancel));
                rows.push(("Revert sequence edits".into(), Pick::RevertSteps(key)));
                "Confirm reset"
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

    fn fighter_bit(kind: i32) -> u128 {
        1u128.checked_shl(kind as u32).unwrap_or(0)
    }

    pub(super) fn toggle_favorite_fighter(&mut self, presets: &MenuPresets) {
        if !self.browsing_without_fighter { return; }
        let Some(list) = &self.dropdown else { return };
        let Some((_, Pick::Fighter(kind))) = list.rows.get(self.menu_action_cursor.unwrap_or(0)) else { return };
        let kind = *kind;
        self.favorite_fighters ^= Self::fighter_bit(kind);
        self.open_dropdown("Change fighter", presets);
        self.menu_action_cursor = self.dropdown.as_ref().and_then(|list| {
            list.rows.iter().position(|row| matches!(row.1, Pick::Fighter(k) if k == kind))
        });
        self.appearance_status = Some("Favorites changed".into());
        self.content_changed();
    }

    pub(super) fn action_count(&self) -> usize {
        self.dropdown.as_ref().map_or_else(|| self.menu_actions().len(), |list| list.rows.len())
    }

    pub(super) fn dropdown_command(&self, cursor: usize) -> Option<&'static str> {
        match self.dropdown.as_ref()?.rows.get(cursor)?.1 {
            Pick::Command(action) => Some(action),
            _ => None,
        }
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
            Some(Pick::Controller(player)) if self.appearance_page()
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
            Some(Pick::Page(page)) => self.open_category(page),
            Some(Pick::ResetValue(i)) if self.tuning_page && self.tuning_visible(i) => {
                self.tuning.0[i] = None;
                self.tuning_edited();
                self.changed();
            }
            Some(Pick::ResetAll) if self.tuning_page => {
                self.tuning = self.saved_tuning;
                self.tuning_row = self.tuning_visible_index(self.tuning_row);
                self.recipes_edited("Saved settings restored");
                self.changed();
            }
            Some(Pick::ResetAppearance) if self.appearance_page()
                && self.appearance_row == Self::RESTORE_APPEARANCE => self.apply_appearance_action(),
            Some(Pick::RevertSteps(key)) if self.recipe_editing => {
                if self.editor.as_mut().is_some_and(|e| e.revert_steps(key)) {
                    self.recipes_edited("Restored saved steps");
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
