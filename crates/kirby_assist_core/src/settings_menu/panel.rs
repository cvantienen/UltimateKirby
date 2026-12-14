//! Cached presentation text for the selected row; no execution state or native UI dependencies.
use super::*;
use crate::fighters::fighter_tuning;
use crate::fighters::fighter_tuning::Tuning;

impl MenuSelection {
    pub fn recipe_panel(&self, presets: &MenuPresets) -> RecipePanel {
        let mut panel = if let Some(cursor) = self.menu_action_cursor {
            RecipePanel {
                header: vec!["Actions".into()],
                body: self
                    .menu_actions()
                    .iter()
                    .map(|label| (*label).into())
                    .collect(),
                focus: Some(cursor),
                ..Default::default()
            }
        } else {
            self.recipe_panel_contents(presets)
        };
        if self.menu_action_cursor.is_some() {
            panel.rows = panel
                .body
                .iter()
                .map(|label| PanelRow {
                    field: None,
                    widget: PanelWidget::Action {
                        label: label.clone(),
                    },
                })
                .collect();
        }
        while panel.rows.len() < panel.body.len() {
            panel.rows.push(PanelRow {
                field: None,
                widget: PanelWidget::Text,
            });
        }
        panel.footer.clear();
        panel
    }

    fn recipe_panel_contents(&self, presets: &MenuPresets) -> RecipePanel {
        if self.battle_logs_page() {
            return RecipePanel::default();
        }
        if self.training_tab_focus {
            return RecipePanel {
                body: Self::TRAINING_CATEGORIES
                    .iter()
                    .map(|label| (*label).into())
                    .collect(),
                focus: Some(self.training_category as usize),
                ..Default::default()
            };
        }
        if self.appearance_page() {
            return self.appearance_panel();
        }
        if self.mode_rule_list && !self.managing() {
            return self.mode_rules_panel(presets);
        }
        if self.tuning_page {
            return self.tuning_panel();
        }
        let Some(slot) = self.row.slot() else {
            return RecipePanel {
                header: vec![self.row.label().into()],
                ..Default::default()
            };
        };
        let index = self.choices[slot as usize];
        if let Some(catalog) = self.catalog.as_ref().filter(|c| c.active()) {
            return self.catalog_panel(catalog, presets);
        }
        let builtin = self
            .source(presets, slot, index)
            .and_then(|source| source.builtin());
        if let Some(builtin) = builtin {
            return RecipePanel {
                header: vec![builtin.label().into()],
                ..Default::default()
            };
        }
        if !self.recipe_editing {
            return RecipePanel::default();
        }
        self.recipe_editor_panel(presets, slot, index)
    }
    fn tuning_panel(&self) -> RecipePanel {
        let row = self.tuning_visible_index(self.tuning_row);
        let mut panel = RecipePanel {
            header: vec!["FIGHTER SETTINGS / Explicit save".into()],
            body: (0..fighter_tuning::COUNT)
                .filter(|i| self.tuning_visible(*i))
                .map(|i| self.tuning_line(i, i == row))
                .collect(),
            focus: Some((0..row).filter(|i| self.tuning_visible(*i)).count()),
            ..Default::default()
        };
        for i in (0..fighter_tuning::COUNT).filter(|i| self.tuning_visible(*i)) {
            let value = self.tuning.0[i].unwrap_or(self.tuning_values[i]);
            let (min, max, _) = Tuning::bounds(i);
            let label = fighter_tuning::LABELS[i].to_owned();
            let shown = self
                .tuning_line(i, false)
                .split_once(": ")
                .unwrap()
                .1
                .to_owned();
            let widget = if Tuning::is_bool(i) {
                PanelWidget::Toggle {
                    label,
                    enabled: value == 1.0,
                }
            } else {
                PanelWidget::Meter {
                    label,
                    value: shown,
                    fraction: if max > min && value.is_finite() {
                        ((value - min) / (max - min)).clamp(0.0, 1.0)
                    } else {
                        0.0
                    },
                }
            };
            panel.rows.push(PanelRow {
                field: Some(PanelField::Tuning(i)),
                widget,
            });
        }
        panel
    }
    /// One fighter-setting row: value plus where that value comes from.
    fn tuning_line(&self, i: usize, selected: bool) -> String {
        let custom = self.tuning.0[i];
        let value = custom.unwrap_or(self.tuning_values[i]);
        let (_, _, step) = Tuning::bounds(i);
        let decimals = if step >= 1.0 {
            0
        } else if step >= 0.1 {
            1
        } else {
            2
        };
        let shown = if Tuning::is_bool(i) {
            if value == 1.0 {
                "ON".into()
            } else {
                "OFF".into()
            }
        } else if matches!(
            i,
            fighter_tuning::AUTO_WALK_LEDGE_PERCENT | fighter_tuning::AUTO_WALK_SPACING_PERCENT
        ) {
            format!("{value:.0}%")
        } else if matches!(
            i,
            fighter_tuning::AUTO_SPACING_GROUND_RETREAT_STICK
                | fighter_tuning::AUTO_SPACING_AIR_RETREAT_STICK
        ) {
            format!("{:.0}%", value * 100.0)
        } else if Tuning::frames(i) {
            format!("{value:.decimals$} frames")
        } else {
            format!("{value:.decimals$} units")
        };
        let origin = if custom.is_some() {
            " [custom]"
        } else if i == fighter_tuning::GRAB_RANGE {
            " [fighter reference]"
        } else if Tuning::frames(i) {
            " [policy default]"
        } else {
            " [estimate]"
        };
        format!(
            "{} {}: {shown}{origin}",
            if selected { ">" } else { " " },
            fighter_tuning::LABELS[i]
        )
    }
    fn catalog_panel(&self, catalog: &catalog::Catalog, presets: &MenuPresets) -> RecipePanel {
        let mut header = catalog.lines();
        let body = if header.is_empty() {
            vec![]
        } else {
            header.split_off(1)
        };
        let mut panel = RecipePanel {
            header,
            body,
            source_owned: true,
            ..Default::default()
        };
        match &catalog.mode {
            catalog::Mode::Actions(selected) => {
                panel.focus = Some(*selected);
                panel.rows = panel
                    .body
                    .iter()
                    .map(|text| PanelRow {
                        field: None,
                        widget: PanelWidget::Action {
                            label: text[2..].to_owned(),
                        },
                    })
                    .collect();
            }
            catalog::Mode::Name {
                text,
                cursor,
                picker,
            } => {
                let name = String::from_utf8_lossy(text);
                let position = name[..*cursor].chars().count() + 1;
                let character = name[*cursor..].chars().next().unwrap_or(' ');
                panel.rows = vec![
                    PanelRow {
                        field: None,
                        widget: PanelWidget::Field {
                            label: "Name".into(),
                            value: name.to_string(),
                        },
                    },
                    PanelRow {
                        field: None,
                        widget: PanelWidget::Field {
                            label: "Character".into(),
                            value: format!(
                                "{position} of {}: {character}\n{}",
                                name.chars().count(),
                                panel.body[1]
                            ),
                        },
                    },
                    PanelRow {
                        field: None,
                        widget: PanelWidget::Choice {
                            label: "Name picker".into(),
                            value: match picker {
                                catalog::NamePicker::Alphabet => "Alphabet",
                                catalog::NamePicker::Terms => "Predefined terms",
                            }
                            .into(),
                        },
                    },
                ];
            }
            catalog::Mode::Delete => {
                if let Some(name) = self.delete_presentation(presets) {
                    panel.rows.push(PanelRow {
                        field: None,
                        widget: PanelWidget::Field {
                            label: "Delete option".into(),
                            value: format!("{name}\n{}", panel.body[0]),
                        },
                    });
                }
            }
            catalog::Mode::Closed => {}
        }
        panel
    }
    /// The recipe editor (or its read-only preview) with the page hints around it.
    fn recipe_editor_panel(
        &self,
        presets: &MenuPresets,
        slot: PresetSlot,
        index: usize,
    ) -> RecipePanel {
        let key = (slot as usize, index);
        let mut panel = if let Some(editor) = self.editor.as_ref().filter(|e| e.has(key)) {
            editor.panel(key, self.recipe_editing)
        } else {
            let sequence = self
                .source(presets, slot, index)
                .map(|s| s.sequence())
                .unwrap_or_else(editor::RecipeEditor::custom);
            editor::RecipeEditor::preview_panel(sequence)
        };
        if let Some((row, _)) = self.mode_editor_origin.as_ref() {
            panel
                .header
                .insert(0, format!("MODE RESPONSE: {}", row.label()));
        }
        if let Some(status) = &self.save_status {
            panel.footer.push(status.clone());
        }
        if self.preview_slot.is_some() {
            panel
                .header
                .insert(0, "TEST RUNNING | X or a menu change cancels".into());
        }
        panel
    }
}
