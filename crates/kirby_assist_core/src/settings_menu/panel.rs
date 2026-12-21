//! Cached presentation text for the selected row; no execution state or native UI dependencies.
use super::*;
use crate::config::fighter as fighter_tuning;
use crate::config::fighter::Tuning;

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
        if self.battle_logs_page() { return RecipePanel::default(); }
        if self.appearance_page() {
            return self.appearance_panel();
        }
        if self.tuning_page {
            return self.tuning_panel();
        }
        let Some(slot) = self.row.slot() else {
            return RecipePanel { header: vec![self.row.label().into()], ..Default::default() };
        };
        let index = self.choices[slot as usize];
        if let Some(catalog) = self.catalog.as_ref().filter(|c| c.active()) {
            return self.catalog_panel(catalog, presets);
        }
        let builtin = self.source(presets, slot, index).and_then(|source| source.builtin());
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
        let mut panel =
            RecipePanel { header: vec!["FIGHTER SETTINGS / Explicit save".into()], ..Default::default() };
        for i in self.tuning_rows() {
            if i == row { panel.focus = Some(panel.body.len()); }
            if i >= fighter_tuning::COUNT {
                let section = i - fighter_tuning::COUNT;
                let state = if self.tuning_section_expanded(section) { "[-]" } else { "[+]" };
                let label = format!("{state} {}", Self::TUNING_SECTIONS[section]);
                panel.push_body(label.clone(), PanelWidget::Action { label });
            } else {
                let value = self.resolved_tuning_value(i);
                let (_, _, step) = Tuning::bounds(i);
                let full = fighter_tuning::LABELS[i];
                let label = Self::tuning_row_label(i).to_owned();
                let shown = self.tuning_value(i, value, step);
                panel.push_field(format!("{full}: {shown}"), Some(PanelField::Tuning(i)),
                    PanelWidget::Choice { label, value: shown });
            }
        }
        panel
    }

    // The section and value columns already show the context and units.
    // Keep full schema labels for the focused summary and settings search.
    pub fn tuning_row_label(i: usize) -> &'static str {
        use crate::config::fighter::*;
        match i {
            STAND_DISTANCE => "Walk stop distance",
            CROUCH_RANGE => "Crouch horizontal gap",
            CROUCH_HEIGHT => "Crouch vertical gap",
            AUTO_GRAB_CLOSE => "Shield grab range",
            GRAB_DODGE_HEIGHT => "Dodge height tolerance",
            GRAB_DODGE_LOOKAHEAD => "Grab dodge forecast",
            AUTO_SPACING_ENGAGEMENT_RANGE => "Estimated attack reach",
            AUTO_SPACING_ENGAGEMENT_HEIGHT => "Est. cross-axis coverage",
            AUTO_WALK_LEDGE_PERCENT => "Ledge stick cap",
            TECH_FLOOR_ORIGIN => "Floor probe origin Y",
            TECH_CEILING_ORIGIN => "Ceiling probe origin Y",
            TECH_FLOOR_PADDING => "Floor extra reach",
            TECH_CEILING_PADDING => "Ceiling extra reach",
            TECH_WALL_MID => "Middle wall probe Y",
            _ => LABELS[i]
                .trim_end_matches(" (units)").trim_end_matches(" (frames)"),
        }
    }

    fn tuning_value(&self, i: usize, value: f32, step: f32) -> String {
        let decimals = if step >= 1.0 {
            0
        } else if step >= 0.1 {
            1
        } else {
            2
        };
        let shown = if matches!(i, fighter_tuning::AUTO_WALK_LEDGE_PERCENT) {
            format!("{value:.0}%")
        } else if i == fighter_tuning::AUTO_SPACING_POKE {
            match value as u8 {
                1 => "Forward tilt",
                2 => "Down tilt",
                3 => "Up tilt",
                _ => "Automatic",
            }.to_owned()
        } else if i == fighter_tuning::AUTO_SPACING_AERIAL {
            match value as u8 {
                1 => "Fair / Bair",
                2 => "Forward air",
                3 => "Back air",
                4 => "Up air",
                5 => "Down air",
                _ => "Automatic",
            }.to_owned()
        } else if Tuning::frames(i) {
            format!("{value:.decimals$} frames")
        } else {
            format!("{value:.decimals$} units")
        };
        if self.tuning.0[i].is_some() { format!("{shown} *") } else { shown }
    }
    fn catalog_panel(&self, catalog: &catalog::Catalog, presets: &MenuPresets) -> RecipePanel {
        let mut panel = catalog.panel();
        if matches!(catalog.mode, catalog::Mode::Delete) {
            if let Some(name) = self.delete_presentation(presets) {
                panel.rows[0].widget =
                    PanelWidget::Field { label: "Delete option".into(), value: name.to_owned() };
            }
        }
        panel
    }
    /// The recipe editor (or its read-only preview) with the page hints around it.
    fn recipe_editor_panel(&self, presets: &MenuPresets, slot: PresetSlot, index: usize) -> RecipePanel {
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
        if self.testing_sequence() {
            panel.header.insert(0, "TEST RUNNING | Select Test / stop sequence to stop".into());
        }
        panel
    }
}
