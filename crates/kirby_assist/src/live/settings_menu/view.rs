//! Cached menu text shared by the native renderer and host rendering tests.
//! Builds the single menu layout only on content changes.
use kirby_assist_core::fighters::fighter_profiles::presets::PresetSlot;
use kirby_assist_core::fighters::fighter_profiles::FighterProfile;
use kirby_assist_core::settings_menu::{MenuRow, MenuSelection, RecipePanel};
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
        let mode = match selection.l_spacing_selected() {
            true if selection.spacing_disabled => 3,
            false if selection.held_ledge_disabled => 3,
            true => 2,
            false => 1,
        };
        self.0.store((u64::from(player_index) << 2) | mode, Ordering::Release);
    }

    pub(super) fn clear(&self) {
        self.0.store(0, Ordering::Release);
    }

    #[cfg(test)]
    pub(super) fn current(&self) -> Option<(u32, &'static CStr, (f32, f32, f32))> {
        self.current_when(true)
    }

    pub(super) fn current_when(&self, active: bool) -> Option<(u32, &'static CStr, (f32, f32, f32))> {
        if !active {
            return None;
        }
        let state = self.0.load(Ordering::Acquire);
        let (label, rgb) = match state & 3 {
            1 => (c"Ledge", (0.45, 0.80, 1.0)),
            2 => (c"Spacing", (1.0, 0.73, 0.42)),
            3 => (c"L off", (0.70, 0.72, 0.76)),
            _ => return None,
        };
        Some(((state >> 2) as u32, label, rgb))
    }
}


#[path = "presentation_cache.rs"]
mod presentation_cache;
use presentation_cache::text_cache;
pub(super) use presentation_cache::Detail;
#[cfg(test)]
#[allow(unused_imports)]
pub(super) use presentation_cache::details;

/// Fully owned, revision-tagged presentation data consumed by the draw callback.
pub(super) struct Snapshot {
    pub(super) location: CString,
    pub(super) commands: Vec<CString>,
    pub(super) command_cursor: Option<usize>,
    pub(super) dropdown: Option<CString>,
    pub(super) command_heading: Option<CString>,
    pub(super) direct_control: Option<&'static CStr>,
    pub(super) directions: &'static [&'static CStr],
    pub(super) shortcut: Option<&'static CStr>,
    pub(super) assistance_off: bool,
    pub(super) summary: Option<CString>,
    pub(super) popup_scroll: u8,
    pub(super) editor_workspace: bool,
    pub(super) editor_note: Option<CString>,
    pub(super) draft: Vec<CString>,
    pub(super) draft_focus: Option<usize>,
    pub(super) telemetry: bool,
    pub(super) telemetry_section: usize,
    pub(super) telemetry_scroll: u8,
    #[cfg(test)]
    pub(super) details: Vec<Detail>,
    #[cfg(test)]
    pub(super) controls: Vec<Detail>,
    pub(super) body_details: Vec<Vec<Detail>>,
    #[cfg(test)]
    pub(super) contextual_help: Option<CString>,
    pub(super) status: Option<CString>,
    pub(super) timing: Vec<(u32, bool)>,
    pub(super) timing_label: Option<CString>,
    pub(super) appearance: kirby_assist_core::settings_menu::Appearance,
    #[cfg(test)]
    pub(super) editing_allowed: bool,
    /// General menu revision represented by this presentation.
    #[cfg(test)]
    pub(super) revision: u64,
    /// Lifecycle generation used to reject snapshots from prior sessions.
    pub(super) generation: u64,
    /// Content revision used to identify changes to visible display strings.
    #[cfg(test)]
    pub(super) content_revision: u64,
    /// Recipe revision represented by this presentation.
    #[cfg(test)]
    pub(super) recipe_revision: u64,
    /// Effective auto-mash value represented by the rows.
    #[cfg(test)]
    pub(super) auto_mash: bool,
    /// Effective DI/SDI choices, including inherited startup defaults.
    #[cfg(test)]
    pub(super) damage_sticks: [bool; 2],
    /// Whether this snapshot represents the quick-menu layout.
    #[cfg(test)]
    pub(super) quick: bool,
    /// Whether button-choice rows are part of the layout.
    #[cfg(test)]
    pub(super) buttons: bool,
    /// Whether mode-choice rows are part of the layout.
    #[cfg(test)]
    pub(super) modes: bool,
    /// Whether the Training categories have replaced the legacy all-rows view.
    #[cfg(test)]
    pub(super) training_categories_active: bool,
    /// Selected Training category index.
    pub(super) training_category: u8,
    /// Whether shoulder category navigation is available on this page.
    #[cfg(test)]
    pub(super) category_controls: bool,
    /// Native fighter kind used to build the rows.
    pub(super) fighter: i32,
    /// Currently selected navigation row.
    pub(super) row: MenuRow,
    /// Cached selectable row labels and values.
    pub(super) values: Vec<SavedChoice>,
    /// Optional cached navigation heading.
    #[cfg(test)]
    pub(super) navigation: Option<CString>,
    /// One bounded-list context label per possible cursor position.
    #[cfg(test)]
    pub(super) row_context: Vec<CString>,
    /// Cached panel header lines.
    #[cfg(test)]
    pub(super) header: Vec<CString>,
    /// Cached editor or recipe body lines.
    pub(super) body: Vec<CString>,
    pub(super) body_widgets: Vec<PanelWidget>,
    /// Optional focus index for editor controls.
    pub(super) focus: Option<usize>,
    /// Selected option index in the current preset slot.
    #[cfg(test)]
    pub(super) choice: usize,
    /// Editor state discriminant used by the renderer.
    pub(super) mode: u8,
}
pub(super) enum PanelWidget {
    Text,
    Field { label: CString, value: CString },
    Choice { label: CString, value: CString },
    Meter { label: CString, value: CString, fraction: f32 },
    Toggle { label: CString, enabled: bool },
    Action { label: CString },
}

pub(super) fn panel_widgets(panel: &RecipePanel, body: &[CString]) -> Result<Vec<PanelWidget>, &'static str> {
    use kirby_assist_core::settings_menu::PanelWidget as Widget;
    let text = |value: &str| {
        text_cache::copy(value, !panel.source_owned)
            .map(|text| text.unwrap_or_else(|| c"Invalid menu text (embedded NUL)".to_owned()))
    };
    let mut widgets = Vec::new();
    widgets.try_reserve_exact(body.len()).map_err(|_| "Not enough memory for menu widgets")?;
    for index in 0..body.len() {
        widgets.push(match panel.rows.get(index).map(|row| &row.widget) {
            Some(Widget::Field { label, value }) => PanelWidget::Field {
                label: text(label)?,
                value: text(value)?,
            },
            Some(Widget::Meter { label, value, fraction }) if fraction.is_finite() => PanelWidget::Meter {
                label: text(label)?, value: text(value)?, fraction: fraction.clamp(0.0, 1.0),
            },
            Some(Widget::Choice { label, value } | Widget::Meter { label, value, .. }) => PanelWidget::Choice {
                label: text(label)?,
                value: text(value)?,
            },
            Some(Widget::Toggle { label, enabled }) => PanelWidget::Toggle {
                label: text(label)?,
                enabled: *enabled,
            },
            Some(Widget::Action { label }) => PanelWidget::Action {
                label: text(label)?,
            },
            _ => PanelWidget::Text,
        });
    }
    Ok(widgets)
}

/// Cached row identity, enabled-state hint, and owned display text.
pub(super) struct SavedChoice {
    /// Core menu row represented by this cached label.
    pub(super) row: MenuRow,
    /// Toggle value when the row is a simple ON/OFF control.
    pub(super) enabled: Option<bool>,
    // Complete single-column lines are cached on edits, never formatted in draw.
    /// Owned NUL-terminated full row text for native rendering.
    #[cfg(test)]
    pub(super) line: CString,
    pub(super) label: CString,
    pub(super) value: CString,
    /// Exact visible preset names in controller cycling order; empty for non-preset rows.
    #[cfg(test)]
    pub(super) options: Vec<CString>,
    #[cfg(test)]
    pub(super) selected_option: usize,
}
impl Snapshot {
    #[cfg(test)]
    pub(super) fn row_window(&self) -> (usize, usize, usize) {
        let focus = self.values.iter().position(|v| v.row == self.row).unwrap_or(0);
        (0, self.values.len(), focus)
    }

    /// Tests whether content/layout inputs are reusable apart from cursor and revision.
    #[cfg(test)]
    pub(super) fn reusable(
        &self,
        profile: &FighterProfile,
        selection: &MenuSelection,
        auto_mash: bool,
        generation: u64,
    ) -> bool {
        self.generation == generation
            && self.fighter == profile.fighter_kind
            && self.content_revision == selection.content_revision
            && self.recipe_revision == selection.recipe_revision
            && self.auto_mash == auto_mash
            && self.damage_sticks == selection.damage_sticks()
            && self.appearance == selection.appearance
            && self.assistance_off == selection.assistance_off
            && self.status.as_ref().map(|status| status.to_bytes())
                == status_line(selection).map(str::as_bytes)
            && self.buttons == selection.button_menu
            && self.modes == selection.modes_menu
            && (!self.modes || self.row == selection.row)
            && self.quick == (selection.quick_menu && !selection.tuning_page)
            && self.values.iter().any(|v| v.row == selection.row)
    }
    /// Refreshes cursor, choice positions and contextual help while reusing owned row text.
    #[cfg(test)]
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
        if self.row != selection.row {
            self.contextual_help = None;
        }
        self.row = selection.row;
        self.revision = selection.revision;
        true
    }
    /// Checks layout, fighter, revision, and generation against a publication request.
    #[cfg(test)]
    pub(super) fn matches_request(&self, fighter: i32, revision: u64, generation: u64) -> bool {
        self.matches_session(fighter, generation) && self.revision == revision
    }
    /// Keeps a complete card drawable during updates without crossing session boundaries.
    pub(super) fn matches_session(&self, fighter: i32, generation: u64) -> bool {
        self.fighter == fighter && self.generation == generation
    }
}

/// Converts a boolean toggle to its label, selected index, and option count.
fn toggle_value(enabled: bool) -> (String, usize, usize) {
    ((if enabled { "ON" } else { "OFF" }).to_owned(), usize::from(enabled), 2)
}

#[cfg(test)]
owned_menu_tests! { view;
    /// Regressions for cached menu row labels and choice positions.
    #[path = "../../../tests/unit/live/settings_menu/view.rs"]
    mod row_tests;
}

/// Formats the selected preset display name and its one-based position.
fn slot_value(
    profile: &FighterProfile,
    selection: &MenuSelection,
    slot: PresetSlot,
) -> (String, usize, usize) {
    let raw_index = selection.choices[slot as usize];
    let (index, count) = selection.choice_position(&profile.menu_options, slot);
    let name = selection
        .choice_labels(&profile.menu_options, slot, raw_index)
        .map_or("Unavailable", |(_, name)| name);
    let name = if selection.recipe_modified(slot) { format!("{name} *") } else { name.to_owned() };
    (name, index, count)
}

/// Resolves one menu row into display text and choice position metadata.
fn row_value(
    profile: &FighterProfile,
    selection: &MenuSelection,
    row: MenuRow,
    auto_mash: bool,
) -> Option<(String, usize, usize)> {
    if let Some(slot) = row.slot() {
        return Some(slot_value(profile, selection, slot));
    }
    let toggle = match row {
        MenuRow::AutoMash => auto_mash,
        _ => selection.mode_enabled(row)?,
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
    if selection.assist_rule_page() || selection.recipe_editing || selection.managing() {
        return Ok(Vec::new());
    }
    let mut values = Vec::new();
    values.try_reserve_exact(selection.display_rows().len())
        .map_err(|_| "Not enough memory for menu rows")?;
    for row in selection.visible_rows() {
        let Some((mut name, index, count)) = row_value(profile, selection, row, auto_mash) else {
            continue;
        };
        if !selection.modes_menu && count > 1 && index < count {
            use std::fmt::Write;
            let _ = write!(name, "  {}/{count}", index + 1);
        }
        #[cfg(test)]
        let line = text_cache::copy_text(&format!("{}: {name}", row.label()))?
            .ok_or("Invalid menu row text")?;
        let enabled = (row.slot().is_none() && count == 2).then_some(index == 1);
        let label = text_cache::copy_text(row.label())?.ok_or("Invalid row label")?;
        let value = text_cache::copy_text(&name)?.ok_or("Invalid row value")?;
        #[cfg(test)]
        let options = row.slot().map_or(Ok(Vec::new()), |slot| {
            selection
                .visible_choice_labels(&profile.menu_options, slot)
                .into_iter()
                .map(|(_, name)| CString::new(name).map_err(|_| "Invalid preset option name"))
                .collect::<Result<Vec<_>, _>>()
        })?;
        values.push(SavedChoice {
            row,
            #[cfg(test)]
            line,
            enabled,
            label,
            value,
            #[cfg(test)]
            options,
            #[cfg(test)]
            selected_option: index,
        });
    }
    Ok(values)
}

/// Formats the heading and navigation position for the active page.
#[cfg(test)]
fn navigation_text(profile: &FighterProfile, selection: &MenuSelection, values: &[SavedChoice]) -> String {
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
    let title = if selection.assist_rule_page() {
        "ASSIST RULES"
    } else if selection.tuning_page {
        "FIGHTER SETTINGS"
    } else if selection.quick_menu
        || (selection.training_categories_active && !selection.recipe_editing && !selection.managing())
    {
        list
    } else if selection.modes_menu {
        "MODES"
    } else if selection.managing() {
        "MANAGE LIST"
    } else if selection.recipe_editing {
        "EDIT RECIPE"
    } else {
        let row_number = values.iter().position(|v| v.row == selection.row).map_or(0, |i| i + 1);
        return format!("{name} · {list} · {row_number} of {}", values.len());
    };
    format!("{name} · {title}")
}

fn direct_action(selection: &MenuSelection) -> Option<&'static CStr> {
    if selection.menu_action_cursor.is_some() { return None; }
    if selection.tuning_page && selection.tuning_row >= kirby_assist_core::config::fighter::COUNT {
        let section = selection.tuning_row - kirby_assist_core::config::fighter::COUNT;
        return Some(if selection.tuning_section_expanded(section) {
            c"L+R3  Collapse"
        } else {
            c"L+R3  Expand"
        });
    }
    if selection.appearance_action_selected() {
        return Some(if selection.appearance_row == MenuSelection::RESTORE_APPEARANCE {
            c"L+R3  Restore defaults"
        } else {
            c"L+R3  Undo appearance"
        });
    }
    None
}

fn status_line(selection: &MenuSelection) -> Option<&str> {
    if selection.appearance_page() || selection.tcp_page() {
        let notice = selection.appearance_status.as_deref();
        return match notice {
            Some(s) if s.starts_with("Save failed") || s.starts_with("Saving") || s.starts_with("Cannot")
                || s.contains("unavailable") || s.contains("busy") => notice,
            _ if selection.preferences_modified => Some("Unsaved preferences / Save in Menu settings"),
            Some(s) if s.starts_with("Unsaved") || s.contains("unsaved") => None,
            _ => notice,
        };
    }
    selection.save_status.as_deref().or_else(|| selection.has_edits().then_some("Unsaved fighter edits"))
}

fn command_help(selection: &MenuSelection, commands: &[CString]) -> Option<&'static str> {
    if let Some(title) = selection.dropdown_title() {
        return match title {
            "Fighter" if selection.preferences_modified => Some("Save favorites in Menu settings"),
            "Pages" => Some("Choose a page or press L+Down to stay here"),
            "Confirm reset" => Some("Choose Cancel to keep your changes"),
            _ => None,
        };
    }
    let command = commands.get(selection.menu_action_cursor?)?.to_str().ok()?;
    Some(match command {
        "Navigate" => "Jump between steps or edit timing and rules",
        "Edit steps" => "Insert, move, duplicate or delete a step",
        "Clipboard" => "Copy inputs or load steps from another sequence",
        "History" => "Undo, redo or restore saved steps",
        "Sequence" => "Manage this sequence and its default assignment",
        "Rule" => "Rename or delete this reaction rule",
        "Save all edits" => "Save changes for this fighter only",
        "Choose fighter" => "Browse favorites, recent fighters and the full roster",
        "Changes" => "Compare current values with saved settings",
        _ => return None,
    })
}

fn navigation_hints(selection: &MenuSelection, direct: bool) -> &'static [&'static CStr] {
    if selection.dropdown_title() == Some("Fighter") {
        &[c"L+Left/Right Select", c"L+ZL/ZR Jump 8", c"L+L3 Favorite", c"L+Down Back"]
    } else if selection.menu_action_cursor.is_some() {
        &[c"L+Left/Right Select", c"L+Down Back"]
    } else if direct {
        &[c"L+Up/Down Row"]
    } else if selection.telemetry_page() {
        &[c"L+Up/Down Scroll"]
    } else if selection.editor_tool_title() == Some("Button combination") {
        &[c"L+Up/Down Button", c"L+Left/Right Toggle"]
    } else if selection.editor_picker_step().is_some() {
        &[c"L+Up/Down Move", c"L+Left/Right Group"]
    } else if selection.managing() || selection.editor_tool_title().is_some() {
        &[c"L+D-pad Navigate"]
    } else if selection.assist_rule_page() && !selection.recipe_editing {
        &[c"L+Up/Down Rule"]
    } else if selection.recipe_editing || selection.appearance_page() || selection.tuning_page {
        &[c"L+D-pad Edit"]
    } else if selection.modes_menu && selection.row.slot().is_none() {
        &[c"L+Up/Down Row", c"L+Left/Right Toggle"]
    } else {
        &[c"L+Up/Down Row", c"L+Left/Right Cycle"]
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
    #[cfg(test)]
    let navigation = {
        let text = format!(
            "{} · L: {}",
            navigation_text(profile, selection, &values),
            if selection.l_spacing_selected() { "SPACING" } else { "LEDGE TRAP" }
        );
        Some(text_cache::copy_text(&text)?.ok_or("Invalid menu heading")?)
    };
    let (panel, context) = selection.workspace_panels(&profile.menu_options);
    #[cfg(test)]
    let panel = {
        let mut panel = panel;
        if selection.quick_menu && !selection.tuning_page {
            if selection.testing_sequence() { panel.header.push("TEST RUNNING".into()); }
            panel.header.extend(selection.save_status.clone());
        }
        panel
    };
    let status_source = status_line(selection);
    let status = status_source.map(text_cache::copy_text).transpose()?.flatten();
    let timing = if selection.recipe_editing && !selection.tuning_page {
        selection
            .row
            .slot()
            .and_then(|slot| {
                selection.recipe_preview_timing(&profile.menu_options, slot, selection.choices[slot as usize])
            })
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let timing_label = if timing.is_empty() {
        None
    } else {
        let total: u32 = timing.iter().map(|(frames, _)| frames).sum();
        text_cache::copy_text(&format!(
            "{} / {} inputs  |  {} frames{}",
            timing.len() - 1,
            kirby_assist_core::sequence_config::MAX_ACTIONS,
            total,
            if timing.iter().any(|(_, variable)| *variable) { " + checks" } else { "" }
        ))?
    };
    #[cfg(test)]
    let contextual_help = None;
    // Some help panels repeat the same paragraph in the heading and body.
    // Keep its body copy without hiding status or editor instructions.
    #[cfg(test)]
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
    #[cfg(test)]
    let header = text_cache::copy_lines(&header_lines)?;
    let source_owned_body = panel.source_owned;
    let body = text_cache::copy_lines_with_style(&panel.body, !source_owned_body)?;
    let body_widgets = panel_widgets(&panel, &body)?;
    #[cfg(test)]
    let (mut details, controls) = {
        let mut details = Vec::new();
        let mut controls = Vec::new();
        for line in header_lines.iter() {
            if line.starts_with("Visible menu:") || line.starts_with("Release L to resume") {
                continue;
            }
            let target = if presentation_cache::is_control_line(line) { &mut controls } else { &mut details };
            target.extend(presentation_cache::details(line, true));
        }
        (details, controls)
    };
    let body_details: Vec<Vec<Detail>> = body
        .iter()
        .enumerate()
        .map(|(index, line)| {
            // Typed widgets already own their display fields; only text rows need fragments.
            if !matches!(body_widgets[index], PanelWidget::Text) {
                return Vec::new();
            }
            let text = line.to_str().unwrap_or_default();
            let source_owned = source_owned_body && !presentation_cache::is_control_line(text)
                || selection.managing() && index == 0 && panel.focus.is_none();
            if selection.assist_rule_page()
                && !selection.recipe_editing
                && !selection.managing()
                && !text.starts_with('+')
            {
                // Rule names can contain the same delimiters as chrome: peel only the known suffix.
                let count = 4;
                let mut fields: Vec<&str> = text.rsplitn(count, " | ").collect();
                fields.reverse();
                fields.into_iter().flat_map(|part| presentation_cache::details(part, false)).collect()
            } else {
                presentation_cache::details(text, !source_owned)
            }
        })
        .collect();
    #[cfg(test)]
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

    #[cfg(test)]
    let row_context = Vec::new();
    let editor_workspace = selection.recipe_editing || selection.managing() || selection.assist_rule_page();
    let direct = direct_action(selection);
    let commands = if direct.is_some() {
        Vec::new()
    } else {
        selection.command_labels().into_iter()
            .map(|label| CString::new(label).map_err(|_| "Invalid menu command"))
            .collect::<Result<Vec<_>, _>>()?
    };
    let draft_focus = context.as_ref().and_then(|panel| panel.focus);
    let draft = context.map(|panel| text_cache::copy_lines(&panel.body)).transpose()?.unwrap_or_default();
    let heading = if editor_workspace {
        let section = if selection.managing() {
            if selection.rename_presentation().is_some() { "Rename sequence" }
            else if selection.delete_presentation(&profile.menu_options).is_some() { "Delete sequence?" }
            else { "Sequence library" }
        } else if selection.assist_rule_page() && !selection.recipe_editing {
            "Reaction rules"
        } else {
            selection.editor_tool_title().unwrap_or("Sequence editor")
        };
        let name = selection.row.slot().filter(|_| selection.recipe_editing)
            .and_then(|slot| selection.choice(&profile.menu_options, slot, selection.choices[slot as usize]))
            .map(|choice| choice.name).unwrap_or(selection.row.label());
        let tool = if let Some(step) = selection.editor_picker_step() {
            format!(" / Step {} / {section}", step + 1)
        } else if section == "Sequence editor" {
            String::new()
        } else {
            format!(" / {section}")
        };
        format!("{} / {name}{tool}", profile.name)
    } else {
        let page = MenuSelection::TRAINING_CATEGORIES[selection.current_page() as usize];
        let position = MenuSelection::page_position(selection.current_page()) + 1;
        format!("{position}/{}   {} / {page}", MenuSelection::PAGE_ORDER.len(), profile.name)
    };
    let location = text_cache::copy_text(&heading)?.ok_or("Invalid menu location")?;
    let training_category = selection.current_page();
    let test = selection.test_result.filter(|(slot, index, _, _)|
        selection.row.slot() == Some(*slot) && selection.choices[*slot as usize] == *index
            && !selection.tuning_page && !selection.appearance_page() && !selection.telemetry_page() && !selection.managing());
    let summary = if let Some(help) = command_help(selection, &commands) {
        Some(help.to_owned())
    } else if selection.has_pending_rename() && !selection.managing() && !selection.telemetry_page()
        && !selection.appearance_page() && !selection.tuning_page {
        Some("Rename paused / Reopen Rename to continue".into())
    } else if let Some((_, _, step, reason)) = test {
        let reason = reason.replace('_', " ");
        Some(if step > 0 { format!("Last playback  /  Input {step}  /  {reason}") }
            else { format!("Last playback  /  {reason}") })
    } else if selection.appearance_page() {
        Some(format!("Controller P{}", selection.active_player + 1))
    } else if selection.tuning_page {
        let i = selection.tuning_row;
        use kirby_assist_core::config::fighter::{LABELS, COUNT};
        (i < COUNT).then(|| {
            let saved = selection.setting_value(&selection.saved_tuning, i);
            let base = selection.setting_value(&Default::default(), i);
            format!("{}  /  Saved {saved:.2}  /  Base {base:.2}", LABELS[i])
        })
    } else if !editor_workspace && selection.modes_menu {
        use MenuRow::*;
        let row = selection.row;
        let origin = MenuSelection::tuning_toggle_index(row).map_or("Session only", |i| {
            if selection.tuning.0[i] != selection.saved_tuning.0[i] { "Fighter / Unsaved" }
            else if selection.tuning.0[i].is_some() { "Fighter / Saved" } else { "Fighter / Inherited" }
        });
        let status = match row {
            AutoMash if !auto_mash => "Disabled",
            _ if selection.mode_enabled(row) == Some(false) => "Disabled",
            TripFollowup | FairFollowup if !selection.combo_assist => "Blocked: enable Combo follow-ups",
            IdleCrouch | TiltTurn if !selection.manual_assist => "Blocked: enable Manual tools",
            AutoSpacing if !selection.l_spacing_selected() => "Waiting: switch L mode to Spacing in gameplay",
            HeldLedge if selection.l_spacing_selected() => "Waiting: switch L mode to Ledge in gameplay",
            AutoSpacing if selection.auto_spacing_held() => "Active hold: Spacing",
            HeldLedge | AutoSpacing => "Waiting: hold L",
            _ => "Enabled",
        };
        Some(format!("{origin} / {status}"))
    } else if !editor_workspace && training_category <= 1 {
        selection.row.slot().and_then(|slot| {
            let index = selection.choices[slot as usize];
            let seq = selection.recipe_snapshot(&profile.menu_options, slot, index)?;
            if seq.builtin.is_some() { return Some("Built-in binding".into()); }
            let activation = if !slot.is_button() { "Ledge" } else if seq.while_held { "Hold" } else { "Press" };
            let count = seq.actions().iter().filter(|a| **a != kirby_assist_core::sequence_config::Action::Empty).count();
            Some(format!("{activation}  /  {count} steps  /  Delay {}f", seq.start_delay))
        })
    } else if selection.recipe_editing && !selection.managing() && selection.editor_tool_title().is_none() {
        if selection.testing_sequence() { Some("Test running".into()) }
        else if selection.row.slot().is_some_and(|slot| selection.choice_builtin(&profile.menu_options, slot, selection.choices[slot as usize]).is_none()) {
            selection.recipe_input_error(&profile.menu_options)
        } else { None }
    } else { None };
    let directions = navigation_hints(selection, direct.is_some());
    Ok(Snapshot {
        summary: summary.as_deref().map(text_cache::copy_text).transpose()?.flatten(),
        location,
        command_cursor: selection.menu_action_cursor,
        command_heading: selection.menu_action_cursor.map(|cursor| {
            let title = selection.dropdown_title().map_or("L+R3 Confirm".into(), |title| format!("{title}  L+R3 Confirm"));
            CString::new(format!("{title}   {} / {}", cursor + 1, commands.len())).unwrap()
        }),
        dropdown: selection.dropdown_title().map(|s| CString::new(s).unwrap()),
        direct_control: direct,
        shortcut: if selection.menu_action_cursor.is_some() {
            None
        } else if selection.appearance_page() {
            Some(c"L+L3 Save")
        } else if selection.assistance_switch_visible() {
            Some(if selection.assistance_off { c"L+L3 Assists OFF" } else { c"L+L3 Assists ON" })
        } else if selection.assistance_off {
            Some(c"All assists OFF")
        } else {
            None
        },
        directions,
        assistance_off: selection.assistance_off,
        commands,
        popup_scroll: selection.popup_scroll,
        editor_workspace,
        editor_note: selection.editor_note().map(text_cache::copy_text).transpose()?.flatten(),
        draft,
        draft_focus,
        telemetry: selection.telemetry_page(),
        telemetry_section: usize::from(selection.diagnostics_page()),
        telemetry_scroll: selection.telemetry_scroll,
        #[cfg(test)]
        details,
        #[cfg(test)]
        controls,
        body_details,
        #[cfg(test)]
        contextual_help,
        status,
        timing,
        timing_label,
        appearance: selection.appearance.validated(),
        #[cfg(test)]
        editing_allowed: selection.editing_allowed(),
        #[cfg(test)]
        revision: selection.revision,
        generation,
        #[cfg(test)]
        content_revision: selection.content_revision,
        #[cfg(test)]
        recipe_revision: selection.recipe_revision,
        #[cfg(test)]
        auto_mash,
        #[cfg(test)]
        damage_sticks: selection.damage_sticks(),
        #[cfg(test)]
        quick: selection.quick_menu && !selection.tuning_page,
        #[cfg(test)]
        buttons: selection.button_menu,
        #[cfg(test)]
        modes: selection.modes_menu,
        #[cfg(test)]
        training_categories_active: selection.training_categories_active,
        training_category,
        #[cfg(test)]
        category_controls: !selection.managing()
            && (!selection.recipe_editing || selection.tuning_page)
            && !selection.assist_rule_page(),
        fighter: profile.fighter_kind,
        row: selection.row,
        values,
        #[cfg(test)]
        navigation,
        #[cfg(test)]
        row_context,
        #[cfg(test)]
        header,
        body,
        body_widgets,
        focus: panel.focus,
        #[cfg(test)]
        choice: selection.row.slot().map_or(0, |s| selection.choices[s as usize]),
        mode: if selection.managing() {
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
