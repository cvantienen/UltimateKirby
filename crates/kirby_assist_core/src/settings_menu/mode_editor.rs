//! Separate Training assist rule lists; legacy saved identities remain stable.
use super::*;
use crate::policies::reaction_rules::Rule;
use crate::policies::reaction_rules::SelfState;
use crate::policies::reaction_rules::Trigger;
impl MenuSelection {
    pub(super) fn mode_trigger(row: MenuRow) -> Option<Trigger> {
        match row {
            MenuRow::SpotPunish => Some(Trigger::SpotDodge),
            MenuRow::RollRules => Some(Trigger::Roll),
            MenuRow::GrabDodge => Some(Trigger::GrabDodged),
            MenuRow::OutOfShield => Some(Trigger::ShieldHit),
            _ => None,
        }
    }
    pub(super) fn auto_mode_events(&self, row: MenuRow) -> Option<&'static [Trigger]> {
        if !self.simplified_reactions {
            return None;
        }
        match row {
            MenuRow::RollRules => Some(&Trigger::AUTO_EVENTS),
            MenuRow::GrabDodge => Some(&[Trigger::AutoGrabDodged]),
            MenuRow::OutOfShield => Some(&[Trigger::AutoShieldGrab, Trigger::AutoShieldBackup]),
            _ => None,
        }
    }
    pub fn assist_rule_page(&self) -> bool {
        self.mode_editor_origin.is_some()
    }
    pub(super) fn restore_mode_choices(&mut self) -> Option<MenuRow> {
        let (row, choices) = self.mode_editor_origin.take()?;
        self.mode_rule_list = false;
        self.mode_rule_cursor = 0;
        self.choices = choices;
        self.row = row;
        Some(row)
    }
    pub(super) fn mode_entries(
        &self,
        presets: &MenuPresets,
        row: MenuRow,
    ) -> Vec<(u8, PresetSlot, usize)> {
        let events = self.auto_mode_events(row);
        let Some(trigger) = events
            .and_then(|events| events.first().copied())
            .or_else(|| Self::mode_trigger(row))
        else {
            return vec![];
        };
        let mut result = Vec::new();
        for slot in PresetSlot::ALL {
            for index in self.all_choices(presets, slot) {
                let Some(sequence) = self.recipe_snapshot(presets, slot, index) else {
                    continue;
                };
                let r = sequence.reaction;
                if r.active()
                    && events.map_or(r.trigger.family() == trigger.family(), |events| {
                        events.contains(&r.trigger)
                    })
                {
                    let order = if events.is_some() {
                        r.trigger.simple().unwrap_or(7)
                    } else {
                        usize::from(r.priority)
                    };
                    result.push((order, (r.priority, slot, index)));
                }
            }
        }
        result.sort_by_key(|(order, _)| *order);
        result.into_iter().map(|(_, entry)| entry).collect()
    }
    fn missing_auto_events(
        &self,
        presets: &MenuPresets,
        events: &[Trigger],
        entries: &[(u8, PresetSlot, usize)],
    ) -> Vec<Trigger> {
        events
            .iter()
            .copied()
            .filter(|trigger| {
                !entries.iter().any(|(_, slot, index)| {
                    self.recipe_snapshot(presets, *slot, *index)
                        .is_some_and(|sequence| sequence.reaction.trigger == *trigger)
                })
            })
            .collect()
    }
    pub(super) fn open_mode_list(&mut self, _presets: &MenuPresets, row: MenuRow) {
        if Self::mode_trigger(row).is_none() {
            return;
        }
        if self.mode_editor_origin.is_none() {
            self.mode_editor_origin = Some((row, self.choices));
        }
        self.mode_rule_list = true;
        self.mode_rule_cursor = 0;
        self.auto_add_event = 0;
        self.recipe_editing = false;
        self.modes_menu = false;
        self.quick_menu = false;
        self.button_menu = false;
        self.menu_hidden = false;
        self.tuning_page = false;
    }
    /// Chooses the mode rule.
    fn choose_mode_rule(&mut self, presets: &MenuPresets, slot: PresetSlot, index: usize) {
        self.row = MenuRow::ALL
            .into_iter()
            .find(|r| r.slot() == Some(slot))
            .unwrap();
        self.choices[slot as usize] = index;
        self.mode_rule_list = false;
        self.modes_menu = false;
        self.quick_menu = false;
        self.button_menu = false;
        self.open_editor(presets, slot);
    }
    /// Adds the mode rule.
    fn add_mode_rule(&mut self, presets: &MenuPresets, row: MenuRow) {
        let Some(mut trigger) = Self::mode_trigger(row) else {
            return;
        };
        let entries = self.mode_entries(presets, row);
        if let Some(events) = self.auto_mode_events(row) {
            let missing = self.missing_auto_events(presets, events, &entries);
            let missing = missing
                .get(self.auto_add_event % missing.len().max(1))
                .copied();
            let Some(event) = missing else {
                self.save_status =
                    Some("One recipe per event: edit the existing Auto react entry".into());
                return;
            };
            trigger = event;
        }
        if entries.len() >= crate::policies::reaction_rules::MAX_RULES_PER_MODE {
            self.save_status =
                Some("Eight rules in this assist; delete one before adding another".into());
            return;
        }
        let slot = match trigger {
            Trigger::ShieldHit | Trigger::SpotDodge => PresetSlot::Attack,
            Trigger::LedgeRegrab => PresetSlot::Drop,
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
                name: if trigger.simple().is_some() {
                    format!("{} sequence", trigger.auto_name())
                } else {
                    format!("{} rule", row.label())
                },
                sequence,
                new: true,
                dirty: true,
                ..Default::default()
            },
        );
        self.recipe_revision = self.recipe_revision.wrapping_add(1);
        self.save_status =
            Some("New assist rule: configure conditions/actions, then Y to save".into());
        self.choose_mode_rule(presets, slot, next);
    }

    fn new_mode_sequence(&self, trigger: Trigger) -> crate::sequence_config::Sequence {
        let mut sequence = editor::RecipeEditor::custom();
        sequence.reaction = Rule {
            trigger,
            state: SelfState::Grounded,
            ..Rule::default()
        };
        if trigger.simple().is_some() {
            let (range, height) = match trigger {
                Trigger::AutoShieldGrab | Trigger::AutoShieldBackup => (
                    self.tuning.auto_grab_range(
                        self.y_fighter_kind,
                        self.tuning_values[crate::fighters::fighter_tuning::GRAB_RANGE],
                    ),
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
    pub(super) fn open_mode_response(
        &mut self,
        presets: &MenuPresets,
        row: MenuRow,
        cycle: Option<bool>,
    ) {
        let entries = self.mode_entries(presets, row);
        if entries.is_empty() {
            self.add_mode_rule(presets, row);
            return;
        }
        let current = entries
            .iter()
            .position(|(_, s, i)| self.row.slot() == Some(*s) && self.choices[*s as usize] == *i)
            .unwrap_or(0);
        let index = cycle.map_or(0, |forward| super::cycle(current, entries.len(), forward));
        self.mode_rule_cursor = index;
        let (_, slot, index) = entries[index];
        self.choose_mode_rule(presets, slot, index);
    }
    pub(super) fn mode_cursor_to_current(&mut self, presets: &MenuPresets) {
        if let Some((row, _)) = self.mode_editor_origin.as_ref() {
            let entries = self.mode_entries(presets, *row);
            if let Some(i) = entries.iter().position(|(_, s, i)| {
                self.row.slot() == Some(*s) && self.choices[*s as usize] == *i
            }) {
                self.mode_rule_cursor = i;
            }
        }
    }
    pub(super) fn mode_rules_panel(&self, presets: &MenuPresets) -> RecipePanel {
        let Some((row, _)) = self.mode_editor_origin.as_ref() else {
            return RecipePanel::default();
        };
        let entries = self.mode_entries(presets, *row);
        let simple = self.auto_mode_events(*row).is_some();
        let mut panel = RecipePanel {
            header: vec![
                format!("{} / SEQUENCES", row.label()),
                if simple {
                    "One recipe per event. Commit once; no rule priorities.".into()
                } else {
                    "Priority 1 first; first matching rule runs".into()
                },
            ],
            ..Default::default()
        };
        for (priority, slot, index) in &entries {
            let choice = self.choice(presets, *slot, *index).unwrap();
            let r = self
                .recipe_snapshot(presets, *slot, *index)
                .unwrap()
                .reaction;
            if simple {
                panel.body.push(format!(
                    "{} | {} | Max X {} | Max Y {}",
                    choice.name,
                    r.trigger.token(),
                    r.max,
                    r.height
                ));
                continue;
            }
            panel.body.push(format!(
                "P{priority}  {} | {} | X {}-{} | Y {} | {}",
                choice.name,
                r.trigger.token(),
                r.min,
                r.max,
                r.height,
                r.side.token()
            ));
        }
        if let Some(events) = self.auto_mode_events(*row) {
            let missing = self.missing_auto_events(presets, events, &entries);
            panel.body.push(
                missing
                    .get(self.auto_add_event % missing.len().max(1))
                    .map_or("All event sequences configured".into(), |t| {
                        format!("+ Add {} (Left/Right: choose)", t.auto_name())
                    }),
            );
        } else {
            panel.body.push("+ Add rule".into());
        }
        panel.source_owned = true;
        let can_add = !simple
            || self.auto_mode_events(*row).is_some_and(|events| {
                !self
                    .missing_auto_events(presets, events, &entries)
                    .is_empty()
            });
        panel.rows = panel
            .body
            .iter()
            .enumerate()
            .map(|(index, label)| PanelRow {
                field: None,
                widget: if index < entries.len() || can_add {
                    PanelWidget::Action {
                        label: label.clone(),
                    }
                } else {
                    PanelWidget::Text
                },
            })
            .collect();
        panel.focus = Some(self.mode_rule_cursor.min(entries.len()));
        panel
            .footer
            .push("Up/Down: rule (hold) | ZL/ZR or R + Up/Down: jump 8".into());
        panel
            .footer
            .push("A/R3: edit | X: add | Y: manage | B/L3: back".into());
        panel.footer.push(if simple {
            "Roll/spot/air: Auto react toggle; grabs/backup: Automatic grabs; grab-dodge follow-up: Grab avoidance".into()
        } else {
            "Rules run from this assist's ON/OFF setting; separate from ledge choices".into()
        });
        if let Some(status) = &self.save_status {
            panel.footer.push(status.clone());
        }
        panel
    }
    pub(super) fn mode_list_input(
        &mut self,
        presets: &MenuPresets,
        buttons: u32,
        pressed: u32,
    ) -> bool {
        use crate::shared::native_input::MAPPER_A as A;
        use crate::shared::native_input::MAPPER_B as B;
        let Some((row, _)) = self.mode_editor_origin.as_ref() else {
            return false;
        };
        let row = *row;
        if self.recipe_editing
            && !self.managing()
            && !self.editor.as_ref().is_some_and(|e| e.command_active())
            && pressed & MENU_L3 != 0
        {
            self.mode_cursor_to_current(presets);
            self.show_quick();
            return true;
        }
        if !self.mode_rule_list || self.managing() {
            return false;
        }
        let pad = buttons & (DPAD_SIDES | DPAD_UP | DPAD_DOWN);
        let repeat = self.hold.step(if pad == DPAD_UP || pad == DPAD_DOWN {
            pad
        } else {
            0
        });
        let pressed = pressed | if repeat { pad } else { 0 };
        if pressed
            & (A | B
                | MAPPER_X
                | MAPPER_Y
                | MENU_STICK_CLICK
                | MENU_L3
                | DPAD_UP
                | DPAD_DOWN
                | DPAD_LEFT
                | DPAD_RIGHT
                | MAPPER_ZL
                | MAPPER_ZR)
            == 0
        {
            return true;
        }
        let revision_before = self.recipe_revision;
        let entries = self.mode_entries(presets, row);
        self.mode_rule_cursor = self.mode_rule_cursor.min(entries.len());
        if self.auto_mode_events(row).is_some()
            && self.mode_rule_cursor == entries.len()
            && pressed & (DPAD_LEFT | DPAD_RIGHT) != 0
        {
            let missing = self
                .auto_mode_events(row)
                .unwrap()
                .len()
                .saturating_sub(entries.len());
            if missing > 0 {
                self.auto_add_event = cycle(
                    self.auto_add_event % missing,
                    missing,
                    pressed & DPAD_RIGHT != 0,
                );
            }
        } else if pressed & (B | MENU_L3) != 0 {
            self.restore_mode_choices();
            self.modes_menu = true;
            self.row = row;
        } else if pressed & (DPAD_DOWN | DPAD_UP | MAPPER_ZL | MAPPER_ZR) != 0 {
            let forward = pressed & (DPAD_DOWN | MAPPER_ZR) != 0;
            let steps = if buttons & (MAPPER_R | MAPPER_ZL | MAPPER_ZR) != 0 {
                8
            } else {
                1
            };
            self.mode_rule_cursor = if steps == 1 {
                cycle(self.mode_rule_cursor, entries.len() + 1, forward)
            } else if forward {
                (self.mode_rule_cursor + steps).min(entries.len())
            } else {
                self.mode_rule_cursor.saturating_sub(steps)
            };
        } else if pressed & MAPPER_X != 0
            || pressed & (A | MENU_STICK_CLICK) != 0 && self.mode_rule_cursor == entries.len()
        {
            self.add_mode_rule(presets, row);
        } else if pressed & (A | MENU_STICK_CLICK | MAPPER_Y) != 0 {
            if let Some((_, slot, index)) = entries.get(self.mode_rule_cursor).copied() {
                self.choose_mode_rule(presets, slot, index);
                if pressed & MAPPER_Y != 0 {
                    self.mode_rule_list = true;
                    self.recipe_editing = false;
                    self.manage_input(presets, B, B);
                }
            }
        }
        self.pad_quarantine |= buttons
            & (DPAD_SIDES
                | DPAD_UP
                | DPAD_DOWN
                | bindings::BUTTON_MASK
                | MAPPER_R
                | MAPPER_ZL
                | MAPPER_ZR);
        if self.recipe_revision != revision_before {
            self.changed();
        } else {
            self.content_changed();
        }
        true
    }
}

#[cfg(test)]
#[path = "../../tests/unit/settings_menu_mode_editor.rs"]
mod tests;
