//! Cached presentation text for the selected row; no execution state or native UI dependencies.
use super::*;
use crate::fighter_tuning::{self, Tuning};

impl MenuSelection {
    /// Returns the `recipe_panel` result.
    pub fn recipe_panel(&self, presets: &MenuPresets) -> RecipePanel {
        if let Some(cursor) = self.menu_actions {
            return RecipePanel {
                header: vec!["MENU ACTIONS".into()],
                body: self.menu_action_labels().iter().enumerate().map(|(index, label)| {
                    format!("{} {label}", if cursor == index { ">" } else { " " })
                }).collect(),
                footer: vec![
                    "Hold L: menu controls | Up/Down: move | Left/Right: adjust | R3: select | Minus: show/hide | Release L: gameplay".into(),
                ],
                focus: Some(cursor),
            };
        }
        let mut panel = self.recipe_panel_contents(presets);
        if !self.lightweight {
            panel.footer.insert(0, "Visible menu: hold L + D-pad for menu controls | Release L to return L and held D-pad inputs to gameplay".into());
        } else if self.unified {
            panel.footer.insert(0, "Visible menu: hold L for menu controls | Release L for gameplay | Release used buttons before gameplay resumes".into());
        }
        if self.unified && !self.menu_editing_allowed && !self.network_page() && !self.logs_page() {
            panel.footer = vec![
                "Visible menu: hold L + D-pad for menu controls | Release L for gameplay | Minus: close".into(),
                "Choice and assist-mode controls remain available; sequence editing, testing and file saves are only in Training.".into(),
            ];
        }
        let controls = "Hold L: menu controls | Up/Down: move | Left/Right: adjust | R3: select | Minus: show/hide | Release L: gameplay";
        for line in panel.header.iter_mut().chain(&mut panel.body).chain(&mut panel.footer) {
            if ["A:", "B:", "X:", "Y:", "ZL:", "ZR:", "R3:", "R3/L3:", "R+Left/Right:", "Hold R:", "L3:", "Hold L + ", "L + Left/Right:", "Up/Down:", "Left/Right:"].iter().any(|key| {
                line.starts_with(key) || line.contains(&format!(" | {key}")) || line.contains(&format!("   {key}"))
            }) {
                *line = controls.into();
            }
        }
        panel.footer.retain(|line| {
            !line.starts_with("Visible menu:")
                && !line.starts_with("Hold L")
                && !line.starts_with("Release L")
                && !line.starts_with("Up/Down:")
                && !line.starts_with("ZL/ZR:")
                && !line.starts_with("R+")
                && !line.starts_with("L +")
                && !line.starts_with("R3:")
                && !line.starts_with("Minus:")
                && !line.starts_with("Left/Right:")
                && !line.starts_with("D-pad ")
                && !line.starts_with("A:")
                && !line.starts_with("B:")
                && !line.starts_with("X:")
                && !line.starts_with("Y:")
                && !line.starts_with("R3/L3:")
        });
        panel.footer.push(controls.into());
        panel
    }

    fn recipe_panel_contents(&self, presets: &MenuPresets) -> RecipePanel {
        if self.logs_page() && !self.training_tab_focus {
            return RecipePanel {
                header: vec!["Logs | Live indicators + four transitions".into()],
                body: vec![if self.logging_paused {
                    "Menu indicators OFF — no capture or retained events".into()
                } else {
                    "Menu indicators ON — desktop diagnostics are independent".into()
                }],
                footer: vec!["Select Actions to view log controls".into()],
                ..RecipePanel::default()
            };
        }
        if self.appearance_page() && !self.training_tab_focus {
            return self.appearance_panel();
        }
        if self.mode_rule_list && !self.managing() {
            return self.mode_rules_panel(presets);
        }
        if !self.lightweight && self.training_tab_focus {
            return RecipePanel {
                header: vec![format!(
                    "{} | {}",
                    self.row.label(),
                    Self::TRAINING_CATEGORIES[(self.training_category as usize).min(Self::TRAINING_CATEGORIES.len() - 1)]
                )],
                body: vec!["Hold L: Up/Down chooses a category; R3 opens it".into()],
                footer: vec![
                    "Hold L + D-pad: choose category | L + R3: open category | Minus: close".into(),
                ],
                focus: None,
            };
        }
        if self.network_page() {
            return self.network_panel();
        }
        if self.tuning_page {
            return self.tuning_panel();
        }
        let Some(slot) = self.row.slot() else {
            let help = match self.row {
                MenuRow::AutoTech => "ON requests a shield input near an observed techable collision. OFF stops automatic tech requests. Missing collision data or game lockout can prevent a tech.",
                MenuRow::AutoMash => "Toggle automatic escape inputs for supported trapped states. This cannot shorten states where the game does not accept mash inputs.",
                MenuRow::IdleCrouch => "ON allows Kirby's idle crouch input when eligible. OFF leaves idle posture to you; manual movement still takes priority.",
                MenuRow::TiltTurn => "ON allows facing inputs for supported tilt attacks toward the observed target. OFF keeps your facing; unavailable observations cannot guide a turn.",
                MenuRow::SpotPunish => "ON enables configured reactions to opponent spot dodges. OFF disables them. A recipe still needs a matching observed event and valid range.",
                MenuRow::GrabDodge => "ON enables eligible responses to an observed incoming grab. OFF stops them. Detection and game action availability limit success.",
                MenuRow::AutoLedge => "ON enables selected ledge responses and spacing. OFF returns ledge control to you. Inputs do not alter ledge invulnerability or attack reach.",
                MenuRow::OutOfShield => "ON enables configured automatic grab responses. OFF stops those responses. The target must satisfy the configured observation and range checks.",
                MenuRow::ShieldPressure => "ON enables configured reactions to observed shield pressure. OFF disables them. Only matching recipes run; this does not guarantee a shield break.",
                MenuRow::RollRules => "ON enables authored automatic reactions. OFF disables them. First matching enabled rule runs; configure its event, range and inputs before use.",
                MenuRow::AutoReflect => "ON enables the supported fighter's reflect inputs for observed projectiles. OFF stops them. Missing projectile data or unavailable moves can prevent reflection.",
                MenuRow::AutoCounter => "Counter activation is assigned in Button recipes. Lucina only: hold the assigned button for detected-threat counter requests; release to stop.",
                MenuRow::AutoDi => "ON enables experimental launch-direction stick assistance. OFF keeps your launch input. This changes controller direction only and cannot guarantee survival.",
                MenuRow::AutoSdi => "ON enables experimental hitstop stick pulses. OFF keeps your input. Only eligible observed hitstop is used; this does not alter damage or knockback.",
                MenuRow::FighterSettings => "Open this fighter's numeric settings. Distances are world units; input timing is frames, not animation speed.",
                MenuRow::ButtonsPage => "Choose a physical button, then its normal action, built-in helper or input recipe. Custom assignments replace that button's normal action; saved bindings are preserved.",
                MenuRow::ModesPage => "Choose which assist modes are enabled, or edit their event recipes. Enabling a mode still requires its observations and safety conditions.",
                MenuRow::LedgePage => "Choose recipes for observed ledge options. Timing starts at recognition; these inputs cannot change the opponent's invulnerability or your hitboxes.",
                MenuRow::RollRead => "Legacy roll-read control is not selectable. Use Auto react event recipes instead.",
                _ => "Select a recipe to inspect its inputs, timing and conditions.",
            };
            return RecipePanel {
                header: vec![self.row.label().into()],
                body: vec![help.into()],
                footer: vec![
                    "Hold L + Up/Down: select | Hold L + Left/Right: adjust or toggle".into(),
                    "ZL/ZR: category | R + L+D-pad: jump 8 | R3: open | Minus: close".into(),
                    "Release L to resume its assigned gameplay mode; D-pad sequences remain available after releasing L.".into(),
                ],
                focus: None,
            };
        };
        let index = self.choices[slot as usize];
        if let Some(catalog) = self.catalog.as_ref().filter(|c| c.active()) {
            return self.catalog_panel(catalog);
        }
        let builtin = self
            .source(presets, slot, index)
            .and_then(|source| source.builtin());
        if let Some(builtin) = builtin {
            return RecipePanel {
                header: vec![builtin.label().into()],
                body: vec![
                    match builtin {
                        crate::button_bindings::Builtin::LModeSwap => "Press to switch L between ledge trap and auto spacing. Hold L to run the selected mode; release to stop. Switching while held cancels the old mode immediately.",
                        crate::button_bindings::Builtin::AutoSpacing | crate::button_bindings::Builtin::AutoSpacingToggle => "Retired spacing assignment. Use L mode swap, then hold L for spacing.",
                        crate::button_bindings::Builtin::Counter => "Hold to request a counter against a detected threat; release to stop. Lucina only; unavailable or unobserved threats cannot be countered.",
                        crate::button_bindings::Builtin::CounterToggle => "Press to enable threat-based counter requests; press again to stop. Lucina only; no guaranteed counter against every attack.",
                        crate::button_bindings::Builtin::Normal => "Uses this button's normal game action; no standalone assist or recipe runs.",
                        _ => "Uses the existing input helper; no input recipe runs. The game still decides whether the action is available.",
                    }.into(),
                    if builtin == crate::button_bindings::Builtin::Normal {
                        "Keeps the button's normal action. Use menu actions to manage or add a custom sequence."
                    } else {
                        "This assignment replaces the button's normal action. Assign it to another button to move its control."
                    }.into(),
                ],
                footer: vec!["Use menu actions to save or manage this assignment.".into()],
                focus: None,
            };
        }
        self.recipe_editor_panel(presets, slot, index)
    }
    /// Returns the `tuning_panel` result.
    fn tuning_panel(&self) -> RecipePanel {
        let row = self.tuning_visible_index(self.tuning_row);
        RecipePanel {
            header: vec![
                format!(
                    "FIGHTER SETTINGS / {} / Training only",
                    Self::TUNING_GROUPS[self.tuning_group.min(Self::TUNING_GROUPS.len() - 1)]
                ),
                fighter_tuning::HINTS[row].into(),
            ],
            body: (0..fighter_tuning::COUNT)
                .filter(|i| self.tuning_group_visible(*i))
                .map(|i| self.tuning_line(i, i == row))
                .collect(),
            footer: [
                Some("Hold L + Up/Down: select | Hold L + Left/Right: adjust (hold numbers)".into()),
                Some(
                    "Hold L + R + Left/Right: settings group | ZL/ZR: menu category | Hold L + R + Up/Down: jump 8"
                        .into(),
                ),
                Some("Release L to resume its assigned gameplay mode; held D-pad inputs resume as gameplay inputs.".into()),
                Some("X: reset value | Y alone: save | B/R3: back | Minus: close".into()),
                self.save_status.clone(),
            ]
            .into_iter()
            .flatten()
            .collect(),
            focus: Some((0..row).filter(|i| self.tuning_group_visible(*i)).count()),
        }
    }
    fn network_panel(&self) -> RecipePanel {
        let states = [self.lan_enabled, self.lan_receiving, self.telemetry_enabled, self.log_stream_enabled];
        let labels = [
            "Training only: allow Workbench editor reads (UDP 4244)",
            "Training only: allow computer to save config edits",
            "Raw telemetry stream (desktop UDP 4245)",
            "Log stream (desktop UDP 4245)",
        ];
        let hints = [
            "Training only. Authorize editor reads independently of stream selection.",
            "Training only. Keep editor open; save/discard local drafts first.",
            "Initially OFF. Raw telemetry and Log stream can run independently or together.",
            "Initially OFF. Rich diagnostics require an active desktop connection; independent of menu indicators.",
        ];
        RecipePanel {
            header: vec!["Connection".into()],
            body: labels.iter().enumerate().map(|(i, label)| {
                format!("{} {}: {}", if i == self.network_row { ">" } else { " " }, label, if states[i] { "ON" } else { "OFF" })
            }).collect(),
            footer: [
                Some("Select Actions to change connection settings | Private LAN only".into()),
                Some(if self.logging_paused { "Menu indicators OFF" } else { "Menu indicators ON" }.into()),
                self.appearance.show_help.then(|| hints[self.network_row.min(3)].into()),
                self.appearance.show_help.then(|| "Editor permissions expire outside Training. Traffic is unencrypted.".into()),
                (!self.lan_editing_allowed()).then(|| "Remote edits blocked / Training + clean drafts required".into()),
                self.lan_status.clone(),
                self.telemetry_status.clone(),
            ].into_iter().flatten().collect(),
            focus: Some(self.network_row.min(3)),
        }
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
        } else if i == 0
            || i == 7
            || i == fighter_tuning::AUTO_SPACING_GROUND_RETREAT_STICK
            || i == fighter_tuning::AUTO_SPACING_AIR_RETREAT_STICK
        {
            format!("{:.0}%", value * 100.0)
        } else if Tuning::frames(i) {
            format!("{value:.decimals$} frames")
        } else {
            format!("{value:.decimals$} units")
        };
        let origin = if custom.is_some() {
            " [custom]"
        } else if i == 1 {
            " [fighter reference]"
        } else if i < 14
            || matches!(
                i,
                fighter_tuning::AUTO_DI_DEFAULT | fighter_tuning::AUTO_SDI_DEFAULT
            )
        {
            " [default]"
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
    /// Returns the `catalog_panel` result.
    fn catalog_panel(&self, catalog: &catalog::Catalog) -> RecipePanel {
        let mut header = catalog.lines();
        let body = if header.is_empty() {
            vec![]
        } else {
            header.split_off(1)
        };
        let mut panel = RecipePanel {
            focus: body.iter().position(|l| l.starts_with('>')),
            header,
            body,
            footer: vec![],
        };
        if matches!(&catalog.mode, catalog::Mode::Actions(_)) {
            panel
                .footer
                .push("Use R3 to choose the focused item; select Actions for more options.".into());
        }
        if let Some(status) = &self.save_status {
            panel.footer.push(status.clone());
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
        if !self.editor.as_ref().is_some_and(|e| e.command_active()) {
            panel.footer.push(if self.recipe_editing {
                "Use the Actions menu for step tools and recipe options.".into()
            } else {
                "Use the Actions menu to manage this list.".into()
            });
            if self.recipe_editing {
                panel
                    .footer
                    .push("D-pad Up/Down selects fields; Left/Right adjusts values.".into());
                if !self.lightweight {
                    panel.footer.push("Release L to resume its assigned gameplay mode; held D-pad inputs resume as gameplay inputs.".into());
                }
            }
        }
        if let Some((row, _)) = self.mode_editor_origin.as_ref() {
            panel
                .header
                .insert(0, format!("MODE RESPONSE: {}", row.label()));
            panel
                .footer
                .push("Use menu actions to change rules or return to the rule list.".into());
        }
        if let Some(status) = &self.save_status {
            panel.footer.push(status.clone());
        }
        if self.preview_slot.is_some() {
            panel
                .header
                .insert(0, "TEST RUNNING | X or a menu change cancels".into());
        }
        if self.recipe_editing && !self.lightweight {
            if let Some(editor) = self.editor.as_ref().filter(|e| e.reference_visible()) {
                let hint_slot = if self.mode_editor_origin.is_some() {
                    PresetSlot::X
                } else {
                    slot
                };
                panel.header.extend(reference::hints(
                    self.y_fighter_kind,
                    hint_slot,
                    editor.reference_label(key),
                ));
            }
        }
        panel
    }
}
