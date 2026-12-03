//! Cached menu text shared by the native renderer and host rendering tests.
//! Technical: Caches formatted menu text and exposes shared rendering snapshots.
//! Plain English: This module prepares menu labels so the renderer can display them.
//! Builds only on content changes; lightweight contains option rows only.
use kirby_assist_core::{
    fighter_profiles::{presets::PresetSlot, FighterProfile},
    settings_menu::{MenuRow, MenuSelection, RecipePanel},
};
use std::{
    ffi::{CStr, CString},
    sync::atomic::{AtomicU64, Ordering},
};

/// Menu-independent, allocation-free publication of the selected L mode.
pub(super) struct BattleHud(AtomicU64);
impl BattleHud {
    pub(super) const fn new() -> Self {
        Self(AtomicU64::new(0))
    }

    pub(super) fn publish(&self, selection: &MenuSelection, player_index: u32) {
        let mode = if selection.l_spacing_selected() { 2 } else { 1 };
        self.0
            .store((u64::from(player_index) << 2) | mode, Ordering::Release);
    }

    pub(super) fn clear(&self) {
        self.0.store(0, Ordering::Release);
    }

    pub(super) fn current(&self) -> Option<(u32, &'static CStr, (f32, f32, f32))> {
        let state = self.0.load(Ordering::Acquire);
        let (label, rgb) = match state & 3 {
            1 => (c"Ledge", (0.45, 0.80, 1.0)),
            2 => (c"Spacing", (1.0, 0.73, 0.42)),
            _ => return None,
        };
        Some(((state >> 2) as u32, label, rgb))
    }
}

#[cfg_attr(test, path = "../../../tests/unit/live/settings_menu/view")]
mod text_cache {
    //! Explicit owned C-string copies for cached UI. Never reuse a Vec<String>
    //! allocation as Vec<CString> or transfer the source strings' byte allocations.
    //! Technical: Copies display strings into separately owned, valid native C strings.
    //! Plain English: Makes safe text copies for the menu renderer.
    use std::ffi::CString;

    /// Copies valid UTF-8 bytes into an independently owned NUL-terminated CString.
    pub(super) fn copy_text(text: &str) -> Result<Option<CString>, &'static str> {
        if text.as_bytes().contains(&0) {
            return Ok(None);
        }
        let size = text.len().checked_add(1).ok_or("Menu text is too large")?;
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(size)
            .map_err(|_| "Not enough memory for menu text")?;
        // The Switch host font may lack punctuation glyphs; keep cached UI text portable.
        for character in text.chars() {
            let fallback = match character {
                '·' | '•' | '–' | '—' => Some(b'-'),
                '→' | '›' => Some(b'>'),
                '←' | '‹' => Some(b'<'),
                _ => None,
            };
            if let Some(byte) = fallback {
                bytes.push(byte);
            } else {
                let mut encoded = [0; 4];
                bytes.extend_from_slice(character.encode_utf8(&mut encoded).as_bytes());
            }
        }
        bytes.push(0);
        // Safe constructor, including empty strings: every retained entry owns at
        // least the NUL byte. Exact capacity avoids a shrink/reallocation step.
        CString::from_vec_with_nul(bytes)
            .map(Some)
            .map_err(|_| "Invalid menu text")
    }
    /// Reserves and copies each display line into separately owned C strings.
    pub(super) fn copy_lines(lines: &[String]) -> Result<Vec<CString>, &'static str> {
        let mut cached = Vec::new();
        cached
            .try_reserve_exact(lines.len())
            .map_err(|_| "Not enough memory for menu rows")?;
        for source in lines {
            cached.push(copy_text(source)?.unwrap_or_else(|| {
                c"Invalid menu text (embedded NUL)".to_owned()
            }));
        }
        Ok(cached)
    }

    #[cfg(test)]
    /// Ownership and text-validity regressions for native display copies.
    #[path = "text_cache_tests.rs"]
    mod tests;
}

#[path = "presentation_cache.rs"]
mod presentation_cache;
pub(super) use presentation_cache::Detail;

/// Fully owned, revision-tagged presentation data consumed by the draw callback.
pub(super) struct Snapshot {
    pub(super) details_open: bool,
    pub(super) details_scroll: i32,
    pub(super) details_session: u64,
    pub(super) details_document: Vec<CString>,
    pub(super) details_reader: Vec<CString>,
    pub(super) details: Vec<Detail>,
    pub(super) controls: Vec<Detail>,
    pub(super) body_details: Vec<Vec<Detail>>,
    pub(super) contextual_help: Option<CString>,
    pub(super) status: Option<CString>,
    pub(super) timing: Vec<(u32, bool)>,
    pub(super) timing_label: Option<CString>,
    pub(super) diagnostics: Vec<CString>,
    pub(super) appearance: kirby_assist_core::settings_menu::Appearance,
    pub(super) editing_allowed: bool,
    pub(super) browsing_without_fighter: bool,
    /// General menu revision represented by this presentation.
    pub(super) revision: u64,
    /// Lifecycle generation used to reject snapshots from prior sessions.
    pub(super) generation: u64,
    /// Content revision used to identify changes to visible display strings.
    pub(super) content_revision: u64,
    /// Recipe revision represented by this presentation.
    pub(super) recipe_revision: u64,
    /// Effective auto-mash value represented by the rows.
    pub(super) auto_mash: bool,
    /// Effective DI/SDI choices, including inherited startup defaults.
    pub(super) damage_sticks: [bool; 2],
    /// Whether this snapshot represents the quick-menu layout.
    pub(super) quick: bool,
    /// Whether this snapshot omits editor-heavy presentation content.
    pub(super) lightweight: bool,
    /// Whether button-choice rows are part of the layout.
    pub(super) buttons: bool,
    /// Whether mode-choice rows are part of the layout.
    pub(super) modes: bool,
    /// Whether the Training category strip has focus.
    pub(super) training_tab_focus: bool,
    pub(super) navigation_focus: Option<usize>,
    /// Whether the Training categories have replaced the legacy all-rows view.
    pub(super) training_categories_active: bool,
    /// Selected Training category index.
    pub(super) training_category: u8,
    pub(super) logs_offset: usize,
    pub(super) logging_paused: bool,
    /// Whether shoulder category navigation is available on this page.
    pub(super) category_controls: bool,
    /// Native fighter kind used to build the rows.
    pub(super) fighter: i32,
    /// Currently selected navigation row.
    pub(super) row: MenuRow,
    /// Cached selectable row labels and values.
    pub(super) values: Vec<SavedChoice>,
    /// Optional cached navigation heading.
    pub(super) navigation: Option<CString>,
    /// Compact lightweight page and selected mode without control hints.
    pub(super) lightweight_label: Option<CString>,
    /// Cached category labels; drawing never allocates native strings.
    pub(super) categories: Vec<CString>,
    /// One bounded-list context label per possible cursor position.
    pub(super) row_context: Vec<CString>,
    /// Cached panel header lines.
    pub(super) header: Vec<CString>,
    /// Cached editor or recipe body lines.
    pub(super) body: Vec<CString>,
    pub(super) body_widgets: Vec<PanelWidget>,
    /// Cached panel footer lines.
    pub(super) footer: Vec<CString>,
    /// Optional focus index for editor controls.
    pub(super) focus: Option<usize>,
    /// Selected option index in the current preset slot.
    pub(super) choice: usize,
    /// Editor state discriminant used by the renderer.
    pub(super) mode: u8,
}
pub(super) enum PanelWidget {
    Text,
    Field {
        label: CString,
        value: CString,
    },
    Choice {
        label: CString,
        value: CString,
    },
    Toggle {
        label: CString,
        enabled: bool,
    },
    Action {
        label: CString,
    },
    Meter {
        label: CString,
        fraction: f32,
        value: CString,
    },
}

fn panel_widgets(profile: &FighterProfile, selection: &MenuSelection, panel: &RecipePanel, body: &[CString]) -> Vec<PanelWidget> {
    let appearance = selection.appearance.validated();
    body.iter().enumerate()
        .map(|(index, line)| {
            if selection.menu_actions.is_none() {
                if let Some((name, cursor, picker)) = selection.rename_presentation() {
                    match index {
                        0 => return PanelWidget::Field {
                            label: c"Name".to_owned(),
                            value: CString::new(name).unwrap_or_default(),
                        },
                        1 => return PanelWidget::Field {
                            label: c"Character".to_owned(),
                            value: CString::new(format!("{} of {}: {}\n{}", name[..cursor].chars().count() + 1,
                                name.chars().count(), name[cursor..].chars().next().unwrap_or(' '),
                                line.to_string_lossy())).unwrap_or_default(),
                        },
                        2 => return PanelWidget::Choice {
                            label: c"Name picker".to_owned(),
                            value: CString::new(picker).unwrap_or_default(),
                        },
                        _ => {}
                    }
                }
                if index == 0 {
                    if let Some(name) = selection.delete_presentation(&profile.menu_options) {
                        return PanelWidget::Field {
                            label: c"Delete option".to_owned(),
                            value: CString::new(format!("{name}\n{}", line.to_str().unwrap_or_default())).unwrap_or_default(),
                        };
                    }
                }
            }
            if selection.menu_actions.is_some() || selection.training_tab_focus {
                return presentation_cache::form_widget(selection, panel, line.to_str().unwrap_or_default());
            }
            if selection.network_page() {
                let states = [
                    selection.lan_enabled,
                    selection.lan_receiving,
                    selection.telemetry_enabled,
                    selection.log_stream_enabled,
                ];
                let labels = [
                    c"Editor reads (Training)",
                    c"Editor writes (Training)",
                    c"Raw telemetry",
                    c"Log stream",
                ];
                return states.get(index).map_or(PanelWidget::Text, |&enabled| {
                    PanelWidget::Toggle {
                        label: labels[index].to_owned(),
                        enabled,
                    }
                });
            }
            if selection.tuning_page {
                use kirby_assist_core::fighter_tuning::{self, Tuning};
                let source = line.to_str().unwrap_or_default().trim().trim_start_matches("> ");
                if let Some((label, shown)) = source.split_once(": ") {
                    if let Some(setting) = fighter_tuning::LABELS.iter().position(|value| *value == label) {
                        let value = selection.tuning.0[setting].unwrap_or(selection.tuning_values[setting]);
                        let (min, max, _) = Tuning::bounds(setting);
                        if Tuning::is_bool(setting) {
                            return PanelWidget::Toggle {
                                label: CString::new(label).unwrap_or_default(), enabled: value == 1.0,
                            };
                        }
                        return PanelWidget::Meter {
                            label: CString::new(label).unwrap_or_default(),
                            fraction: if max > min && value.is_finite() {
                                ((value - min) / (max - min)).clamp(0.0, 1.0)
                            } else { 0.0 },
                            value: CString::new(shown).unwrap_or_default(),
                        };
                    }
                }
                return PanelWidget::Text;
            }
            if !selection.appearance_page() {
                return presentation_cache::form_widget(selection, panel, line.to_str().unwrap_or_default());
            }
            if index == 0 || index == 3 {
                let value = line.to_str().unwrap_or_default().trim().trim_start_matches("> ")
                    .split_once(": ").map_or("", |(_, value)| value);
                return PanelWidget::Choice {
                    label: if index == 0 { c"Theme" } else { c"Position" }.to_owned(),
                    value: CString::new(value).unwrap_or_default(),
                };
            }
            if index == 7 {
                return PanelWidget::Toggle {
                    label: c"Show help".to_owned(),
                    enabled: appearance.show_help,
                };
            }
            if index == 9 {
                return PanelWidget::Action {
                    label: c"Restore defaults".to_owned(),
                };
            }
            if index == 10 {
                return PanelWidget::Action {
                    label: c"Save appearance".to_owned(),
                };
            }
            let (label, value, min, max, percent) = match index {
                1 => (c"Panel scale", appearance.scale, 50, 200, true),
                2 => (c"Text size", appearance.text_size, 12, 24, false),
                4 => (c"Horizontal inset", appearance.offset_x, 0, 40, true),
                5 => (c"Vertical inset", appearance.offset_y, 0, 40, true),
                6 => (c"Opacity", appearance.opacity, 60, 100, true),
                _ => return PanelWidget::Text,
            };
            PanelWidget::Meter {
                label: label.to_owned(),
                fraction: (value - min) as f32 / (max - min) as f32,
                value: CString::new(format!("{value}{}", if percent { "%" } else { " px" }))
                    .unwrap(),
            }
        })
        .collect()
}

/// Cached row identity, enabled-state hint, and owned display text.
pub(super) struct SavedChoice {
    /// Core menu row represented by this cached label.
    pub(super) row: MenuRow,
    /// Toggle value when the row is a simple ON/OFF control.
    pub(super) enabled: Option<bool>,
    // Complete single-column lines are cached on edits, never formatted in draw.
    /// Owned NUL-terminated full row text for native rendering.
    pub(super) line: CString,
    pub(super) label: CString,
    pub(super) value: CString,
    /// Exact visible preset names in controller cycling order; empty for non-preset rows.
    pub(super) options: Vec<CString>,
    pub(super) selected_option: usize,
}
impl Snapshot {
    /// Category colors stay distinct from save, error, and enabled-state colors.
    pub(super) fn accent_rgb(&self) -> (f32, f32, f32) {
        let category = if self.training_categories_active {
            self.training_category
        } else if self.modes {
            2
        } else if self.buttons {
            1
        } else {
            0
        };
        Self::category_rgb(category)
    }

    pub(super) fn category_rgb(category: u8) -> (f32, f32, f32) {
        match category {
            1 => (0.75, 0.65, 1.0),
            2 => (1.0, 0.73, 0.42),
            3 => (0.96, 0.56, 0.69),
            4 => (0.53, 0.82, 0.62),
            _ => (0.45, 0.80, 1.0),
        }
    }

    /// A centered, bounded option window shared by both renderers.
    pub(super) fn row_window(&self) -> (usize, usize, usize) {
        let focus = self
            .values
            .iter()
            .position(|v| v.row == self.row)
            .unwrap_or(0);
        let start = focus
            .saturating_sub(3)
            .min(self.values.len().saturating_sub(7));
        (start, (start + 7).min(self.values.len()), focus)
    }

    /// Tests whether content/layout inputs are reusable apart from cursor and revision.
    pub(super) fn reusable(
        &self,
        profile: &FighterProfile,
        selection: &MenuSelection,
        auto_mash: bool,
        generation: u64,
    ) -> bool {
        self.lightweight
            && selection.lightweight
            && selection.menu_actions.is_none()
            && self.details_open == selection.details_open
            && self.details_session == selection.details_session
            && self.generation == generation
            && self.fighter == profile.fighter_kind
            && self.content_revision == selection.content_revision
            && self.recipe_revision == selection.recipe_revision
            && self.auto_mash == auto_mash
            && self.damage_sticks == selection.damage_sticks()
            && self.appearance == selection.appearance
            && self.status.as_ref().map(|status| status.to_bytes())
                == selection.save_status.as_deref().map(str::as_bytes)
            && self.buttons == selection.button_menu
            && self.modes == selection.modes_menu
            && self.lightweight_label.is_some() == selection.lightweight
            && self.quick == (selection.quick_menu && !selection.tuning_page)
            && self.values.iter().any(|v| v.row == selection.row)
    }
    /// Refreshes cursor, choice positions and contextual help while reusing owned row text.
    pub(super) fn refresh_cursor(
        &mut self,
        profile: &FighterProfile,
        selection: &MenuSelection,
        auto_mash: bool,
        generation: u64,
    ) -> bool {
        if !self.reusable(profile, selection, auto_mash, generation) {
            return false;
        }
        for value in &mut self.values {
            if let Some(slot) = value.row.slot() {
                value.selected_option = selection.choice_position(&profile.menu_options, slot).0;
            }
        }
        self.choice = selection.row.slot().map_or(0, |slot| selection.choices[slot as usize]);
        self.details_scroll = selection.details_scroll;
        self.navigation_focus = selection.navigation_focus;
        if self.row != selection.row {
            self.contextual_help = presentation_cache::contextual_help(
                selection,
                &selection.recipe_panel(&profile.menu_options),
            );
        }
        self.row = selection.row;
        self.revision = selection.revision;
        true
    }
    /// Checks layout, fighter, revision, and generation against a publication request.
    pub(super) fn matches_request(
        &self,
        lightweight: bool,
        fighter: i32,
        revision: u64,
        generation: u64,
    ) -> bool {
        self.matches_session(lightweight, fighter, generation) && self.revision == revision
    }
    /// Keeps a complete card drawable during updates without crossing session boundaries.
    pub(super) fn matches_session(&self, lightweight: bool, fighter: i32, generation: u64) -> bool {
        self.matches_layout(lightweight) && self.fighter == fighter && self.generation == generation
    }
    /// Compares only the requested lightweight/full layout flag.
    pub(super) fn matches_layout(&self, lightweight: bool) -> bool {
        self.lightweight == lightweight
    }
}

/// Converts a boolean toggle to its label, selected index, and option count.
fn toggle_value(enabled: bool) -> (String, usize, usize) {
    (
        (if enabled { "ON" } else { "OFF" }).to_owned(),
        usize::from(enabled),
        2,
    )
}

#[cfg(test)]
/// Regressions for cached menu row labels and choice positions.
#[path = "../../../tests/unit/live/settings_menu/view/row_tests.rs"]
mod row_tests;

/// Formats the selected preset display name and its one-based position.
fn slot_value(
    profile: &FighterProfile,
    selection: &MenuSelection,
    slot: PresetSlot,
) -> (String, usize, usize) {
    let raw_index = selection.choices[slot as usize];
    let (index, count) = selection.choice_position(&profile.menu_options, slot);
    let name = selection
        .choice(&profile.menu_options, slot, raw_index)
        .map_or_else(
            || "Unavailable".into(),
            |v| {
                format!(
                    "{}{}",
                    v.name,
                    if selection.recipe_modified(slot) {
                        " *"
                    } else {
                        ""
                    }
                )
            },
        );
    let name = if slot.is_button() && selection.rule_button_mask & slot.button() != 0 {
        format!("Toggle rules · saved: {name}")
    } else {
        name
    };
    (name, index, count)
}

/// Resolves one menu row into display text and choice position metadata.
fn row_value(
    profile: &FighterProfile,
    selection: &MenuSelection,
    row: MenuRow,
    auto_mash: bool,
) -> Option<(String, usize, usize)> {
    use kirby_assist_core::{button_bindings::Mode, fighter_kinds::KIRBY};
    if MenuSelection::page_link(row) {
        return Some(("Open >".to_owned(), 0, 0));
    }
    if let Some(slot) = row.slot() {
        return Some(slot_value(profile, selection, slot));
    }
    let toggle = match row {
        MenuRow::IdleCrouch if selection.y_fighter_kind == KIRBY => {
            selection.effective_mode(Mode::IdleCrouch, selection.idle_crouch)
        }
        MenuRow::TiltTurn => selection.effective_mode(Mode::TiltTurn, selection.tilt_turn),
        MenuRow::AutoReflect => selection.auto_reflect,
        MenuRow::AutoCounter => selection.auto_counter,
        MenuRow::OutOfShield => {
            selection.effective_mode(Mode::OutOfShield, selection.out_of_shield)
        }
        MenuRow::ShieldPressure => selection.shield_pressure,
        MenuRow::SpotPunish => selection.effective_mode(Mode::SpotPunish, selection.spot_punish),
        MenuRow::GrabDodge => selection.grab_dodge,
        MenuRow::AutoTech => selection.effective_mode(Mode::AutoTech, selection.auto_tech),
        MenuRow::AutoDi => selection.damage_sticks()[0],
        MenuRow::AutoSdi => selection.damage_sticks()[1],
        MenuRow::AutoLedge => selection.ledge_mode(),
        MenuRow::RollRules => selection.roll_rules,
        MenuRow::AutoMash => auto_mash,
        _ => return None,
    };
    Some(toggle_value(toggle))
}

/// Rows shown in the single-column list, formatted once per rebuild.
/// Builds owned text records for visible rows, reserving their full capacity first.
fn build_values(
    profile: &FighterProfile,
    selection: &MenuSelection,
    auto_mash: bool,
) -> Result<Vec<SavedChoice>, &'static str> {
    let rows: &[MenuRow] = if selection.assist_rule_page() {
        &[]
    } else {
        selection.display_rows()
    };
    let mut values = Vec::new();
    values
        .try_reserve_exact(rows.iter().filter(|r| selection.row_visible(**r)).count())
        .map_err(|_| "Not enough memory for menu rows")?;
    for &row in rows {
        if !selection.row_visible(row) {
            continue;
        }
        let Some((name, index, count)) = row_value(profile, selection, row, auto_mash) else {
            continue;
        };
        let position = if index < count { index + 1 } else { 0 };
        let position_label = if selection.modes_menu
            || count == 0
            || selection.lightweight && row.slot().is_some_and(|s| !s.is_button())
        {
            String::new()
        } else {
            format!("  ({position} of {count})")
        };
        let line = text_cache::copy_text(&format!("{}: {name}{position_label}", row.label()))?
            .ok_or("Invalid menu row text")?;
        let enabled = match name.as_str() {
            "ON" => Some(true),
            "OFF" => Some(false),
            _ => None,
        };
        let label = text_cache::copy_text(row.label())?.ok_or("Invalid row label")?;
        let value = text_cache::copy_text(&format!("{name}{position_label}"))?
            .ok_or("Invalid row value")?;
        let options = row.slot().map_or(Ok(Vec::new()), |slot| {
            selection.visible_choice_labels(&profile.menu_options, slot).into_iter()
                .map(|(_, name)| CString::new(name).map_err(|_| "Invalid preset option name"))
                .collect::<Result<Vec<_>, _>>()
        })?;
        values.push(SavedChoice {
            row,
            line,
            enabled,
            label,
            value,
            options,
            selected_option: index,
        });
    }
    Ok(values)
}

/// Formats the heading and navigation position for the active page.
fn navigation_text(
    profile: &FighterProfile,
    selection: &MenuSelection,
    values: &[SavedChoice],
) -> String {
    let list = if selection.training_categories_active
        && selection.training_category < MenuSelection::TRAINING_CATEGORIES.len() as u8
    {
        MenuSelection::TRAINING_CATEGORIES[selection.training_category as usize]
    } else if selection.button_menu {
        "BUTTON CONFIGS"
    } else {
        "LEDGE TRAPS"
    };
    let name = profile.name;
    if selection.assist_rule_page() {
        format!("{name} · ASSIST RULES")
    } else if selection.network_page() {
        "Connection · streams and Training editor permissions".into()
    } else if selection.tuning_page {
        format!("{name} · FIGHTER SETTINGS")
    } else if selection.training_categories_active && selection.training_tab_focus {
        format!("{name} · {list} · CATEGORY")
    } else if selection.quick_menu {
        format!("{name} · {list}")
    } else if selection.training_categories_active
        && !selection.recipe_editing
        && !selection.managing()
    {
        format!("{name} · {list}")
    } else if selection.modes_menu {
        format!("{name} · MODES")
    } else if selection.managing() {
        format!("{name} · MANAGE LIST")
    } else if selection.recipe_editing {
        format!("{name} · EDIT RECIPE")
    } else {
        let row_number = values
            .iter()
            .position(|v| v.row == selection.row)
            .map_or(0, |i| i + 1);
        format!("{name} · {list} · {row_number} of {}", values.len())
    }
}

/// Selects or constructs the panel content appropriate to the active editor page.
fn recipe_panel(profile: &FighterProfile, selection: &MenuSelection) -> RecipePanel {
    if selection.menu_actions.is_some() {
        selection.recipe_panel(&profile.menu_options)
    } else if selection.lightweight {
        RecipePanel::default()
    } else if selection.tuning_page || selection.network_page() || selection.training_tab_focus {
        selection.recipe_panel(&profile.menu_options)
    } else if selection.quick_menu {
        let mut panel = selection.recipe_panel(&profile.menu_options);
        let mut header = Vec::new();
        if selection.preview_slot.is_some() {
            header.push("TEST RUNNING".into());
        }
        header.extend(selection.save_status.clone());
        panel.header.extend(header);
        panel.footer = vec![
            "Hold L: menu controls | Up/Down: move | Left/Right: adjust | R3: select | Minus: show/hide".into()
        ];
        panel
    } else {
        selection.recipe_panel(&profile.menu_options)
    }
}

/// Builds a revision-tagged snapshot, owning all text required by rendering.
pub(super) fn build(
    profile: &FighterProfile,
    selection: &MenuSelection,
    auto_mash: bool,
    generation: u64,
) -> Result<Snapshot, &'static str> {
    let values = build_values(profile, selection, auto_mash)?;
    // Match pages use the compact label instead of Training's full card.
    let navigation = if selection.lightweight {
        None
    } else {
        let text = format!(
            "{} · L: {}",
            navigation_text(profile, selection, &values),
            if selection.l_spacing_selected() {
                "SPACING"
            } else {
                "LEDGE TRAP"
            }
        );
        Some(text_cache::copy_text(&text)?.ok_or("Invalid menu heading")?)
    };
    let lightweight_label = if selection.lightweight {
        let page = if selection.modes_menu {
            "ASSIST SETTINGS"
        } else if selection.button_menu {
            "BUTTON BINDINGS"
        } else {
            "LEDGE TRAP"
        };
        let mode = if selection.l_spacing_selected() {
            "SPACING"
        } else {
            "LEDGE TRAP"
        };
        Some(
            text_cache::copy_text(&format!("{page} · L: {mode}"))?
                .ok_or("Invalid lightweight page label")?,
        )
    } else {
        None
    };
    let panel = recipe_panel(profile, selection);
    let status_source = if selection.appearance_page() {
        selection.appearance_status.as_deref()
    } else {
        selection.save_status.as_deref()
    };
    let status = status_source.map(text_cache::copy_text).transpose()?.flatten();
    let timing = if !selection.lightweight && !selection.training_tab_focus
        && selection.menu_actions.is_none() && !selection.managing() && !selection.tuning_page
    {
        selection.row.slot().and_then(|slot| selection.recipe_preview_timing(
            &profile.menu_options, slot, selection.choices[slot as usize],
        )).unwrap_or_default()
    } else { Vec::new() };
    let timing_label = if timing.is_empty() { None } else {
        let total: u32 = timing.iter().map(|(frames, _)| frames).sum();
        text_cache::copy_text(&format!("{} scheduled frames{}", total,
            if timing.iter().any(|(_, variable)| *variable) { " + variable checks" } else { "" }))?
    };
    let diagnostics = if !selection.training_tab_focus && selection.menu_actions.is_none() {
        if selection.network_page() {
            text_cache::copy_lines(&[selection.lan_status.clone(), selection.telemetry_status.clone()]
                .into_iter().flatten().collect::<Vec<_>>())?
        } else { Vec::new() }
    } else { Vec::new() };
    // Preserve the complete selected page independently of collapsed chrome/help.
    // The read-only document deliberately retains source text byte-for-byte.
    let complete_panel = selection.recipe_panel(&profile.menu_options);
    let mut document = Vec::new();
    document.extend(complete_panel.header.iter().cloned());
    document.extend(
        values
            .iter()
            .map(|value| value.line.to_string_lossy().into_owned()),
    );
    document.extend(complete_panel.body.iter().cloned());
    document.extend(complete_panel.footer.iter().cloned());
    let details_document = text_cache::copy_lines(&document)?;
    let contextual_help = presentation_cache::contextual_help(selection, &complete_panel);
    let mut details_reader = Vec::new();
    for (index, source) in document.iter().enumerate() {
        let body_start = complete_panel.header.len() + values.len();
        let body_end = body_start + complete_panel.body.len();
        let source_owned_body = (body_start..body_end).contains(&index)
            && (selection.managing() && index == body_start && complete_panel.focus.is_none()
                || complete_panel
                    .header
                    .iter()
                    .any(|line| line.starts_with("COPY RECIPE"))
                || selection.assist_rule_page());
        let source_owned_value = (complete_panel.header.len()..body_start).contains(&index);
        if !source_owned_body && !source_owned_value && presentation_cache::is_control_line(source)
        {
            for detail in presentation_cache::details(source, true) {
                if let Some(label) = detail.label {
                    details_reader.push(label);
                }
                details_reader.push(detail.value);
            }
        } else if let Some(line) = text_cache::copy_text(source)? {
            details_reader.push(line);
        }
    }
    // Some help panels repeat the same paragraph in the heading and body.
    // Keep its body copy without hiding status or editor instructions.
    let header_lines: Vec<String> = panel
        .header
        .iter()
        .filter(|line| {
            !panel.body.iter().any(|body| {
                line.as_str() == body.as_str() || line.strip_prefix("Help: ") == Some(body.as_str())
            })
        })
        .cloned()
        .collect();
    let header = text_cache::copy_lines(&header_lines)?;
    let show_details = selection.training_tab_focus
        || selection.menu_actions.is_some()
        || selection.row.slot().is_some()
        || selection.appearance.show_help
        || selection.recipe_editing
        || selection.managing()
        || selection.tuning_page
        || selection.network_page()
        || selection.appearance_page()
        || selection.logs_page();
    let source_owned_body = selection.managing()
        || panel.header.iter().any(|line| line.starts_with("COPY RECIPE"))
        || selection.assist_rule_page() && !selection.recipe_editing;
    let body = if !show_details {
        Vec::new()
    } else if source_owned_body {
        panel.body.iter().filter_map(|line| CString::new(line.as_str()).ok()).collect()
    } else {
        text_cache::copy_lines(&panel.body)?
    };
    let body_widgets = panel_widgets(profile, selection, &panel, &body);
    let footer = text_cache::copy_lines(&panel.footer)?;
    let mut details = Vec::new();
    let mut controls = Vec::new();
    for line in header_lines.iter().chain(&panel.footer) {
        if line.starts_with("Visible menu:") || line.starts_with("Release L to resume") {
            continue;
        }
        let target = if presentation_cache::is_control_line(line) {
            &mut controls
        } else {
            &mut details
        };
        target.extend(presentation_cache::details(line, true));
    }
    let source_owned_body = selection.managing()
        || panel
            .header
            .iter()
            .any(|line| line.starts_with("COPY RECIPE"));
    let body_details: Vec<Vec<Detail>> = body
        .iter()
        .enumerate()
        .map(|(index, line)| {
            let text = line.to_str().unwrap_or_default();
            let source_owned = source_owned_body && !presentation_cache::is_control_line(text)
                || selection.managing() && index == 0 && panel.focus.is_none();
            if selection.assist_rule_page()
                && !selection.recipe_editing
                && !selection.managing()
                && !text.starts_with('+')
            {
                // Rule names can contain the same delimiters as chrome: peel only the known suffix.
                let count = if selection.simplified_reactions { 4 } else { 5 };
                let mut fields: Vec<&str> = text.rsplitn(count, " | ").collect();
                fields.reverse();
                fields
                    .into_iter()
                    .flat_map(|part| presentation_cache::details(part, false))
                    .collect()
            } else {
                presentation_cache::details(text, !source_owned)
            }
        })
        .collect();
    if panel.focus.is_none()
        && !values.is_empty()
        && selection.row.slot().is_none()
        && !selection.recipe_editing
        && !selection.managing()
    {
        for row in &body_details {
            for detail in row {
                details.push(Detail {
                    label: detail.label.clone(),
                    value: detail.value.clone(),
                    control: detail.control,
                });
            }
        }
    }
    if selection.network_page() {
        if let Some(line) = panel.focus.and_then(|focus| body.get(focus)) {
            details.extend(presentation_cache::details(
                line.to_str().unwrap_or_default(),
                true,
            ));
        }
    }
    let categories = if selection.training_categories_active {
        text_cache::copy_lines(
            &MenuSelection::TRAINING_CATEGORIES
                .iter()
                .map(|s| (*s).to_owned())
                .collect::<Vec<_>>(),
        )?
    } else {
        Vec::new()
    };
    let row_context = text_cache::copy_lines(
        &(0..values.len())
            .map(|focus| {
                let start = focus.saturating_sub(3).min(values.len().saturating_sub(7));
                let end = (start + 7).min(values.len());
                format!(
                    "OPTION {} of {} · {} {}–{} {}",
                    focus + 1,
                    values.len(),
                    if start > 0 { "^" } else { "" },
                    start + 1,
                    end,
                    if end < values.len() { "v" } else { "" }
                )
            })
            .collect::<Vec<_>>(),
    )?;
    Ok(Snapshot {
        details_open: selection.details_open,
        details_scroll: selection.details_scroll,
        details_session: selection.details_session,
        details_document,
        details_reader,
        details,
        controls,
        body_details,
        contextual_help,
        status,
        timing,
        timing_label,
        diagnostics,
        appearance: selection.appearance.validated(),
        editing_allowed: selection.editing_allowed(),
        browsing_without_fighter: selection.browsing_without_fighter,
        revision: selection.revision,
        generation,
        content_revision: selection.content_revision,
        recipe_revision: selection.recipe_revision,
        auto_mash,
        damage_sticks: selection.damage_sticks(),
        quick: selection.quick_menu && !selection.tuning_page,
        lightweight: selection.lightweight,
        buttons: selection.button_menu,
        modes: selection.modes_menu,
        training_tab_focus: selection.training_tab_focus && selection.menu_actions.is_none(),
        navigation_focus: selection.navigation_focus,
        training_categories_active: selection.training_categories_active && selection.menu_actions.is_none(),
        training_category: selection.training_category,
        logs_offset: selection.logs_offset,
        logging_paused: selection.logging_paused,
        category_controls: !selection.lightweight
            && !selection.managing()
            && (!selection.recipe_editing || selection.tuning_page)
            && !selection.assist_rule_page(),
        fighter: profile.fighter_kind,
        row: selection.row,
        values,
        navigation,
        lightweight_label,
        categories,
        row_context,
        header,
        body,
        body_widgets,
        footer,
        focus: panel.focus,
        choice: selection
            .row
            .slot()
            .map_or(0, |s| selection.choices[s as usize]),
        mode: if selection.menu_actions.is_some() {
            5
        } else if selection.managing() {
            2
        } else if selection.tuning_page {
            3
        } else if selection.assist_rule_page() {
            4
        } else {
            u8::from(selection.recipe_editing)
        },
    })
}
