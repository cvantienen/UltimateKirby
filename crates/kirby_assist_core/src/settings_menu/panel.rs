//! Cached presentation text for the selected row; no execution state or native UI dependencies.
use super::*;
use crate::fighters::fighter_tuning;
use crate::fighters::fighter_tuning::Tuning;

impl MenuSelection {
    pub fn editor_note(&self) -> Option<&str> {
        if !self.recipe_editing || self.managing() { return None; }
        let editor = self.editor.as_ref()?;
        let slot = self.row.slot()? as usize;
        if !editor.has((slot, self.choices[slot])) { return None; }
        editor.last_change().filter(|note| !note.starts_with("Last change: "))
    }

    pub fn editor_tool_title(&self) -> Option<&'static str> {
        if !self.recipe_editing || self.managing() { return None; }
        self.editor.as_ref()?.tool_title()
    }

    /// Moving to the command buttons never replaces the active form.
    pub fn recipe_panel(&self, presets: &MenuPresets) -> RecipePanel {
        self.workspace_panels(presets).0
    }

    pub fn workspace_panels(&self, presets: &MenuPresets) -> (RecipePanel, Option<RecipePanel>) {
        if self.mode_rule_list && !self.managing() {
            return self.mode_rules_panel(presets);
        }
        let mut panel = self.recipe_panel_contents(presets);
        panel.rows.resize_with(panel.body.len(), || PanelRow { field: None, widget: PanelWidget::Text });
        panel.footer.clear();
        (panel, self.workspace_context(presets))
    }

    pub fn workspace_commands(&self) -> Vec<&'static str> {
        self.menu_actions().into_iter().map(|a| self.action_label(a)).collect()
    }

    /// The current draft stays visible beside an inline picker, rename or confirmation.
    fn workspace_context(&self, presets: &MenuPresets) -> Option<RecipePanel> {
        let slot = self.row.slot()?;
        let index = self.choices[slot as usize];
        if !self.managing() && !self.recipe_editing { return None; }
        if let Some(editor) = self.editor.as_ref().filter(|e| e.has((slot as usize, index))) {
            return editor.step_list((slot as usize, index));
        }
        self.source(presets, slot, index).map(|s| editor::RecipeEditor::preview_panel(s.sequence()))
    }

    fn recipe_panel_contents(&self, presets: &MenuPresets) -> RecipePanel {
        if self.training_tab_focus {
            return RecipePanel {
                body: Self::PAGE_ORDER.into_iter()
                    .map(|page| Self::TRAINING_CATEGORIES[page as usize].into())
                    .collect(),
                focus: Some(Self::page_position(self.tab_cursor)),
                ..Default::default()
            };
        }
        if self.battle_logs_page() { return RecipePanel::default(); }
        if self.appearance_page() {
            return self.appearance_panel();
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
                body: if self.recipe_editing && slot.is_button() {
                    vec![format!("{} (built-in)", builtin.label()), "Switch to custom sequence".into()]
                } else {
                    Vec::new()
                },
                focus: (self.recipe_editing && slot.is_button()).then_some(1),
                rows: if self.recipe_editing && slot.is_button() {
                    vec![
                        PanelRow { field: None, widget: PanelWidget::Text },
                        PanelRow { field: None, widget: PanelWidget::Action { label: "Switch to custom sequence".into() } },
                    ]
                } else { Vec::new() },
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
            ..Default::default()
        };
        for i in (0..fighter_tuning::COUNT).filter(|i| self.tuning_visible(*i)) {
            let value = self.resolved_tuning_value(i);
            let (min, max, step) = Tuning::bounds(i);
            let label = fighter_tuning::LABELS[i].to_owned();
            let shown = self.tuning_value(i, value, step);
            let marker = if i == row {
                panel.focus = Some(panel.body.len());
                ">"
            } else {
                " "
            };
            panel.body.push(format!("{marker} {label}: {shown}"));
            let fraction = if max > min && value.is_finite() {
                ((value - min) / (max - min)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            panel.rows.push(PanelRow {
                field: Some(PanelField::Tuning(i)),
                widget: PanelWidget::Meter { label, value: shown, fraction },
            });
        }
        panel
    }

    fn tuning_value(&self, i: usize, value: f32, step: f32) -> String {
        let decimals = if step >= 1.0 {
            0
        } else if step >= 0.1 {
            1
        } else {
            2
        };
        let shown = if matches!(
            i,
            fighter_tuning::AUTO_WALK_LEDGE_PERCENT | fighter_tuning::AUTO_WALK_SPACING_PERCENT
                | fighter_tuning::AUTO_SPACING_AGGRESSION
        ) {
            format!("{value:.0}%")
        } else if matches!(i, fighter_tuning::AUTO_SPACING_ADAPT | fighter_tuning::AUTO_SPACING_CORNER) {
            if value == 1. { "On" } else { "Off" }.to_owned()
        } else if i == fighter_tuning::AUTO_SPACING_POKE {
            match value as u8 {
                1 => "Forward tilt",
                2 => "Down tilt",
                _ => "Fighter default",
            }.to_owned()
        } else if i == fighter_tuning::AUTO_SPACING_AIR_RETREAT_STICK {
            format!("{:.0}%", value * 100.0)
        } else if Tuning::frames(i) {
            format!("{value:.decimals$} frames")
        } else {
            format!("{value:.decimals$} units")
        };
        if self.tuning.0[i].is_some() { format!("{shown} *") } else { shown }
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
                panel.body.truncate(3);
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
                            value: format!("{position}/{}  {character}", name.chars().count()),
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
                panel.body.truncate(1);
                if let Some(name) = self.delete_presentation(presets) {
                    panel.rows.push(PanelRow {
                        field: None,
                        widget: PanelWidget::Field {
                            label: "Delete option".into(),
                            value: name.to_owned(),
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
        if self.assist_rule_page() {
            panel.header.insert(0, "Reaction rule".into());
        }
        if let Some(status) = &self.save_status {
            panel.footer.push(status.clone());
        }
        if self.preview_slot.is_some() {
            panel
                .header
                .insert(0, "TEST RUNNING | Select Test / stop sequence to stop".into());
        }
        panel
    }
}
