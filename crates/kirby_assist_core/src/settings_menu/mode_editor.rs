//! Reaction rule lists and their editable response recipes.
use super::*;
use crate::policies::reaction_rules::Rule;
use crate::policies::reaction_rules::Trigger;
pub(super) struct RuleEditorOrigin {
    pub(super) row: MenuRow,
    pub(super) choices: [usize; PresetSlot::COUNT],
    quick: bool,
    buttons: bool,
    assistance: bool,
    tuning: bool,
    tab_focus: bool,
    category: u8,
    categories_active: bool,
}

pub(super) struct RuleEntry {
    slot: PresetSlot,
    index: usize,
    trigger: Trigger,
}

impl MenuSelection {
    fn rule_events(row: MenuRow) -> &'static [Trigger] {
        match row {
            MenuRow::GrabDodge => &[Trigger::AutoGrabDodged],
            MenuRow::OutOfShield => &[Trigger::AutoShieldGrab, Trigger::AutoShieldBackup],
            _ => &Trigger::AUTO_EVENTS,
        }
    }

    fn rule_group(&self) -> MenuRow {
        self.mode_editor_origin
            .as_ref()
            .map_or(MenuRow::RollRules, |origin| match origin.row {
                MenuRow::GrabDodge => MenuRow::GrabDodge,
                MenuRow::OutOfShield | MenuRow::AutoGrab | MenuRow::ShieldBackup => {
                    MenuRow::OutOfShield
                }
                _ => MenuRow::RollRules,
            })
    }

    pub fn assist_rule_page(&self) -> bool {
        self.mode_editor_origin.is_some()
    }

    pub(super) fn restore_mode_choices(&mut self) -> Option<MenuRow> {
        let origin = self.mode_editor_origin.take()?;
        self.mode_rule_list = false;
        self.mode_rule_cursor = 0;
        self.recipe_editing = false;
        self.choices = origin.choices;
        self.row = origin.row;
        self.quick_menu = origin.quick;
        self.button_menu = origin.buttons;
        self.modes_menu = origin.assistance;
        self.tuning_page = origin.tuning;
        self.training_tab_focus = origin.tab_focus;
        self.training_category = origin.category;
        self.training_categories_active = origin.categories_active;
        Some(origin.row)
    }

    pub(super) fn mode_entries(&self, presets: &MenuPresets, row: MenuRow) -> Vec<RuleEntry> {
        let events = Self::rule_events(row);
        let mut entries = Vec::new();
        for slot in PresetSlot::ALL {
            for index in self.all_choices(presets, slot) {
                let sequence = self.recipe_snapshot(presets, slot, index).or_else(|| {
                    self.source(presets, slot, index)
                        .map(|source| source.sequence())
                });
                if let Some(sequence) = sequence {
                    let trigger = sequence.reaction.trigger;
                    if events.contains(&trigger) {
                        entries.push(RuleEntry {
                            slot,
                            index,
                            trigger,
                        });
                    }
                }
            }
        }
        entries.sort_by_key(|entry| entry.trigger.simple().unwrap_or(7));
        entries
    }

    fn missing_events(row: MenuRow, entries: &[RuleEntry]) -> Vec<Trigger> {
        Self::rule_events(row)
            .iter()
            .copied()
            .filter(|trigger| !entries.iter().any(|entry| entry.trigger == *trigger))
            .collect()
    }

    pub(super) fn open_mode_list(&mut self, row: MenuRow) {
        if self.mode_editor_origin.is_none() {
            self.mode_editor_origin = Some(RuleEditorOrigin {
                row,
                choices: self.choices,
                quick: self.quick_menu,
                buttons: self.button_menu,
                assistance: self.modes_menu,
                tuning: self.tuning_page,
                tab_focus: self.training_tab_focus,
                category: self.training_category,
                categories_active: self.training_categories_active,
            });
        }
        self.close_tools();
        self.changed();
        self.mode_rule_list = true;
        self.mode_rule_cursor = 0;
        self.recipe_editing = false;
        self.modes_menu = false;
        self.quick_menu = false;
        self.button_menu = false;
        self.menu_hidden = false;
        self.tuning_page = false;
        self.training_tab_focus = false;
        self.training_category = self
            .mode_editor_origin
            .as_ref()
            .map_or(2, |origin| origin.category);
        self.training_categories_active = false;
    }

    fn choose_mode_rule(&mut self, presets: &MenuPresets, slot: PresetSlot, index: usize) {
        self.changed();
        self.row = Self::QUICK_ROWS[slot as usize];
        self.choices[slot as usize] = index;
        self.open_editor(presets, slot);
    }

    fn add_mode_rule(&mut self, presets: &MenuPresets, row: MenuRow) {
        let entries = self.mode_entries(presets, row);
        let missing = Self::missing_events(row, &entries);
        let Some(&trigger) = missing.get(self.mode_rule_cursor.saturating_sub(entries.len()))
        else {
            self.save_status = Some("All events in this list already have a rule".into());
            return;
        };
        if entries.len() >= crate::policies::reaction_rules::MAX_RULES_PER_MODE {
            self.save_status =
                Some("Eight rules in this assist; delete one before adding another".into());
            return;
        }
        let slot = match trigger {
            Trigger::AutoShieldGrab | Trigger::AutoShieldBackup => PresetSlot::Attack,
            _ => PresetSlot::Roll,
        };
        let next = self.choice_end(presets, slot);
        if next >= slot.max_choices() * 2 {
            self.save_status = Some("Save and restart before adding more options".into());
            return;
        }
        let (id, _) =
            self.fresh_choice_id(presets, slot, &format!("assist_{}", trigger.token()), next);
        let sequence = self.new_mode_sequence(trigger);
        self.catalog_mut().drafts.insert(
            (slot as usize, next),
            catalog::Draft {
                id,
                name: format!("{} sequence", trigger.auto_name()),
                sequence,
                new: true,
                dirty: true,
                ..Default::default()
            },
        );
        self.bump_recipes();
        self.save_status = Some("New rule".into());
        self.choose_mode_rule(presets, slot, next);
    }

    fn new_mode_sequence(&self, trigger: Trigger) -> crate::sequence_config::Sequence {
        let mut sequence = editor::RecipeEditor::custom();
        sequence.reaction = Rule {
            trigger,
            ..Rule::default()
        };
        if trigger.simple().is_some() {
            let (range, height) = match trigger {
                Trigger::AutoShieldGrab | Trigger::AutoShieldBackup => (
                    self.resolved_tuning_value(crate::fighters::fighter_tuning::AUTO_GRAB_CLOSE),
                    24.,
                ),
                trigger if trigger.simple() == Some(2) => (40., 20.),
                _ => (30., 10.),
            };
            sequence.reaction.max = range;
            sequence.reaction.height = height;
            sequence.ground_only = false;
            if trigger == Trigger::AutoShieldGrab {
                sequence.len = 1;
                sequence.actions[0] = crate::sequence_config::Action::Input {
                    buttons: crate::shared::native_input::MAPPER_R,
                    stick: [0.; 2],
                    frames: 4,
                    relative: false,
                };
            }
        }
        sequence
    }
    pub(super) fn confirm_mode_rule(&mut self, presets: &MenuPresets) {
        let row = self.rule_group();
        let entries = self.mode_entries(presets, row);
        if let Some(entry) = entries.get(self.mode_rule_cursor) {
            self.choose_mode_rule(presets, entry.slot, entry.index);
        } else {
            self.add_mode_rule(presets, row);
        }
    }

    pub(super) fn mode_cursor_to_current(&mut self, presets: &MenuPresets) {
        if self.assist_rule_page() {
            let entries = self.mode_entries(presets, self.rule_group());
            if let Some(index) = entries.iter().position(|entry| {
                self.row.slot() == Some(entry.slot)
                    && self.choices[entry.slot as usize] == entry.index
            }) {
                self.mode_rule_cursor = index;
            }
        }
    }

    fn selected_rule_preview(&self, presets: &MenuPresets, entries: &[RuleEntry]) -> Option<RecipePanel> {
        let entry = entries.get(self.mode_rule_cursor)?;
        let sequence = self.recipe_snapshot(presets, entry.slot, entry.index)
            .or_else(|| self.source(presets, entry.slot, entry.index).map(|s| s.sequence()))?;
        Some(editor::RecipeEditor::preview_panel(sequence))
    }

    pub(super) fn mode_rules_panel(&self, presets: &MenuPresets) -> (RecipePanel, Option<RecipePanel>) {
        let row = self.rule_group();
        let entries = self.mode_entries(presets, row);
        let missing = Self::missing_events(row, &entries);
        let mut panel = RecipePanel {
            header: vec![row.label().into()],
            source_owned: true,
            ..Default::default()
        };
        for entry in &entries {
            if let Some(source) = self.source(presets, entry.slot, entry.index) {
                let label = format!("{} / {}", entry.trigger.auto_name(), source.name());
                panel.body.push(label.clone());
                panel.rows.push(PanelRow {
                    field: None,
                    widget: PanelWidget::Action { label },
                });
            }
        }
        for event in missing {
            let label = format!("Add {}", event.auto_name());
            panel.body.push(label.clone());
            panel.rows.push(PanelRow {
                field: None,
                widget: PanelWidget::Action { label },
            });
        }
        if !panel.body.is_empty() {
            panel.focus = Some(self.mode_rule_cursor.min(panel.body.len() - 1));
        }
        (panel, self.selected_rule_preview(presets, &entries))
    }

    pub(super) fn mode_list_input(
        &mut self,
        presets: &MenuPresets,
        buttons: u32,
        pressed: u32,
    ) -> bool {
        if !self.mode_rule_list || self.managing() {
            return false;
        }
        let pad = buttons & (DPAD_SIDES | DPAD_UP | DPAD_DOWN);
        let vertical = pad == DPAD_UP || pad == DPAD_DOWN;
        let repeat = self.hold.step(if vertical { pad } else { 0 });
        if pad.count_ones() != 1 || pressed & pad == 0 && !repeat {
            return true;
        }

        if vertical {
            let row = self.rule_group();
            let entries = self.mode_entries(presets, row);
            let count = entries.len() + Self::missing_events(row, &entries).len();
            if count > 0 {
                self.mode_rule_cursor = cycle(
                    self.mode_rule_cursor.min(count - 1),
                    count,
                    pad == DPAD_DOWN,
                );
            }
        } else if pad == DPAD_RIGHT {
            self.confirm_mode_rule(presets);
        } else if pad == DPAD_LEFT {
            self.show_quick();
        }
        self.content_changed();
        true
    }
}

#[cfg(test)]
#[path = "../../tests/unit/settings_menu_mode_editor.rs"]
mod tests;
