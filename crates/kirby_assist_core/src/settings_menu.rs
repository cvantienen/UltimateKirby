//! Shared in-memory menu state for manual recipes, assist switches and bindings.
//!
//! Minus opens ledge home or closes the current page. Local menu edits and
//! saves are independent of live recipe previews, which require Training
//! gameplay. Navigation reports which buttons belong to the menu.
//!
//! A selection, edit or mode toggle is session state, not an automatic disk
//! write. The live adapter consumes explicit save requests and owns the worker,
//! backups and catalog publication. Private editor/catalog modules remain private;
//! tests are included from `tests/unit` under their owning modules.
mod appearance;
#[cfg(test)]
#[path = "../tests/unit/settings_menu_bindings.rs"]
mod binding_tests;
mod bindings;
#[cfg(test)]
#[path = "../tests/unit/settings_menu_buttons.rs"]
mod button_tests;
mod catalog;
mod choices;
mod editor;
mod dropdown;
mod input;
mod mode_editor;
mod pages;
mod panel;
use crate::config::settings::AssistSettings;
use crate::fighters::fighter_profiles::presets::{MenuPresets, PresetSlot};
use crate::manual_controls::{DPAD_LEFT, DPAD_RIGHT, DPAD_SIDES, DPAD_UP};
use crate::assistance::ledge_trap::DPAD_DOWN;
use crate::shared::native_input::{
    ControlLayout, MAPPER_A, MAPPER_B, MAPPER_DPAD_BUTTONS, MAPPER_L, MAPPER_MINUS, MAPPER_PLUS,
    MAPPER_R, MAPPER_X, MAPPER_Y, MAPPER_ZL, MAPPER_ZR,
};
pub use appearance::{Appearance, MenuPreferences, ThemeScheme, THEMES};
pub use choices::Choice;
pub use editor::{action_presets, RecipeField};

pub use crate::shared::native_input::{MAPPER_L3 as MENU_L3, MAPPER_R3 as MENU_STICK_CLICK};
pub const MENU_TOGGLE_CHORD: u32 = MAPPER_MINUS;
const NAVIGATION_KEYS: u32 = MAPPER_L | MAPPER_DPAD_BUTTONS | MENU_STICK_CLICK | MENU_L3 | MAPPER_ZL | MAPPER_ZR;

/// Ticks a direction must be held before auto-repeat begins.
const MENU_REPEAT_INITIAL_DELAY_TICKS: u16 = 24;
/// Held ticks after which auto-repeat switches to the fast cadence.
const MENU_REPEAT_FAST_MODE_TICKS: u16 = 90;
/// Repeat interval, in ticks, once the fast cadence is active.
const MENU_REPEAT_FAST_INTERVAL_TICKS: u16 = 2;
/// Repeat interval, in ticks, before the fast cadence is reached.
const MENU_REPEAT_SLOW_INTERVAL_TICKS: u16 = 6;

/// Auto-repeat of one held direction: a delay, then a slow and later a fast cadence.
///
/// Rename pickers use the same delay without acceleration.
#[derive(Default)]
pub(crate) struct HoldRepeat {
    /// Direction mask currently being held, or zero when released.
    direction: u32,
    /// Consecutive ticks the current direction has been held.
    ticks: u16,
}
impl HoldRepeat {
    /// Restores the state to its initial configuration.
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }
    /// Track the held direction; true when a repeat is due this sample.
    ///
    /// A zero or changed direction restarts the delay and never repeats.
    pub(crate) fn step(&mut self, direction: u32) -> bool {
        self.repeat(direction, true)
    }

    /// Reject diagonals and reset the repeat delay even on non-repeatable presses.
    fn direction_due(&mut self, pad: u32, pressed: u32, repeatable: bool) -> bool {
        let single = pad.count_ones() == 1;
        let repeat = self.step(if single && repeatable { pad } else { 0 });
        single && (pressed & pad != 0 || repeat)
    }

    fn repeat(&mut self, direction: u32, accelerate: bool) -> bool {
        if direction == 0 || self.direction != direction {
            *self = Self { direction, ticks: 0 };
            return false;
        }
        // Once acceleration is settled, loop a whole slow interval to keep either cadence.
        self.ticks += 1;
        if self.ticks >= MENU_REPEAT_FAST_MODE_TICKS + MENU_REPEAT_SLOW_INTERVAL_TICKS {
            self.ticks -= MENU_REPEAT_SLOW_INTERVAL_TICKS;
        }
        let ticks = self.ticks;
        let interval = if accelerate && ticks >= MENU_REPEAT_FAST_MODE_TICKS {
            MENU_REPEAT_FAST_INTERVAL_TICKS
        } else {
            MENU_REPEAT_SLOW_INTERVAL_TICKS
        };
        ticks >= MENU_REPEAT_INITIAL_DELAY_TICKS
            && (ticks - MENU_REPEAT_INITIAL_DELAY_TICKS).is_multiple_of(interval)
    }
}

/// Checks whether the monitor-button chord is present in the input sample.
pub fn monitor_chord(buttons: u32) -> bool {
    let mask = MAPPER_L | DPAD_DOWN | MENU_STICK_CLICK;
    buttons & mask == mask
}
/// Checks whether the configured menu-toggle chord was newly pressed.
pub fn menu_toggle_pressed(held: u32, pressed: u32) -> bool {
    held & MAPPER_PLUS == 0 && pressed & MAPPER_MINUS != 0
}

/// Only the dedicated L trigger bypasses menu consumption for readiness.
/// Bound D-pad/X/Y inputs must not also reach legacy shortcut observers.
pub fn observation_buttons(physical: u32, consumed: u32) -> u32 {
    physical & !(consumed & !MAPPER_L)
}

// Keep stable row IDs independent of navigation order. Recipe rows follow
// PresetSlot::MANUAL. The rule editor has its own row outside quick navigation.
macro_rules! menu_rows {
    (recipes { $($(#[$attr:meta])* $row:ident = $id:literal => $slot:ident),+ $(,)? }
     assists { $($setting:ident = $number:literal => $label:literal $(: $flag:ident)? $(=> $tuning:ident)?),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub enum MenuRow {
            $($(#[$attr])* $row = $id,)+
            $($setting = $number,)+
            FighterSettings = 31,
            AutoReactRecipe = 52,
        }

        impl MenuSelection {
            pub const ASSIST_ROWS: [MenuRow; [$(MenuRow::$setting),+].len()] = [$(MenuRow::$setting),+];

            pub fn tuning_toggle_index(row: MenuRow) -> Option<usize> {
                match row {
                    $($(MenuRow::$setting => Some(crate::config::fighter::$tuning),)?)+
                    _ => None,
                }
            }

            fn mode_flag(&mut self, row: MenuRow) -> Option<&mut bool> {
                match row {
                    $($(MenuRow::$setting => Some(&mut self.$flag),)?)+
                    _ => None,
                }
            }

            // The two opt-out flags store the inverse of the displayed value.
            pub fn mode_enabled(&self, row: MenuRow) -> Option<bool> {
                let stored = match row {
                    $($(MenuRow::$setting => self.$flag,)?)+
                    _ => return self.tuning_toggle(row),
                };
                let inverted = matches!(row, MenuRow::HeldLedge | MenuRow::AutoSpacing);
                Some(stored != inverted)
            }

            pub const QUICK_ROWS: [MenuRow; PresetSlot::MANUAL.len()] = [$(MenuRow::$row),+];
        }
        impl MenuRow {
            pub const fn slot(self) -> Option<PresetSlot> {
                match self {
                    $(Self::$row => Some(PresetSlot::$slot),)+
                    Self::AutoReactRecipe => Some(PresetSlot::AutoReact),
                    _ => None,
                }
            }
            pub const fn label(self) -> &'static str {
                match self {
                    Self::FighterSettings => "Fighter settings",
                    Self::AutoReactRecipe => PresetSlot::AutoReact.label(),
                    $(Self::$row => PresetSlot::$slot.label(),)+
                    $(Self::$setting => $label),+
                }
            }
        }
    };
}

menu_rows! {
    recipes {
        #[default] Neutral = 0 => Neutral,
        Jump = 1 => Jump,
        Roll = 2 => Roll,
        Attack = 3 => Attack,
        Drop = 4 => Drop,
        XSequence = 5 => X,
        YSequence = 6 => Y,
        DpadUp = 7 => DpadUp,
        DpadDown = 8 => DpadDown,
        DpadLeft = 9 => DpadLeft,
        DpadRight = 10 => DpadRight,
        L3Sequence = 32 => L3,
        R3Sequence = 33 => R3,
    }
    // Display order. A colon binds session state; an arrow binds fighter tuning.
    assists {
        AutoReact = 30 => "Auto React": auto_react,
        AutoShield = 38 => "Auto-shield": auto_shield,
        HeldLedge = 43 => "Ledge trap (hold L)": held_ledge_disabled,
        AutoSpacing = 44 => "Spacing (hold L)": spacing_disabled,
        AutoTech = 15 => "Auto-tech": auto_tech,
        AutoMash = 11 => "Auto-mash",
        ManualAssist = 49 => "Manual tools": manual_assist,
        IdleCrouch = 12 => "Idle crouch": idle_crouch,
        TiltTurn = 13 => "Auto Tilt": tilt_turn,
        ComboAssist = 48 => "Combo follow-ups": combo_assist,
        OutOfShield = 20 => "Out of shield" => OUT_OF_SHIELD_DEFAULT,
        GrabDodge = 14 => "Dodge incoming grabs" => GRAB_DODGE_DEFAULT,
        AutoDi = 36 => "Auto DI (experimental)" => AUTO_DI_DEFAULT,
        AutoSdi = 37 => "Auto SDI (experimental)" => AUTO_SDI_DEFAULT,
        TripFollowup = 50 => "Trip follow-up" => TRIP_FOLLOWUP,
        FairFollowup = 51 => "Fair follow-up" => FAIR_FOLLOWUP,
    }
}

/// Presentation semantics independent of display wording and native UI types.
#[derive(Clone, Debug, PartialEq)]
pub enum PanelWidget {
    Text,
    Field { label: String, value: String },
    Choice { label: String, value: String },
    Toggle { label: String, enabled: bool },
    Action { label: String },
    Meter { label: String, fraction: f32, value: String },
}

/// Stable identity of an editable field, independent of its displayed row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelField {
    Recipe(RecipeField),
    Tuning(usize),
    Appearance(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub struct PanelRow {
    pub field: Option<PanelField>,
    pub widget: PanelWidget,
}

/// Cached presentation data; no execution state or native UI dependencies.
#[derive(Default)]
pub struct RecipePanel {
    pub header: Vec<String>,
    pub body: Vec<String>,
    pub rows: Vec<PanelRow>,
    /// Preserve authored names rather than applying display-chrome substitutions.
    pub source_owned: bool,
    pub footer: Vec<String>,
    pub focus: Option<usize>,
}
impl RecipePanel {
    pub(super) fn push_body(&mut self, text: String, widget: PanelWidget) {
        self.push_field(text, None, widget);
    }

    pub(super) fn push_field(&mut self, text: String, field: Option<PanelField>, widget: PanelWidget) {
        while self.rows.len() < self.body.len() {
            self.rows.push(PanelRow { field: None, widget: PanelWidget::Text });
        }
        self.body.push(text);
        self.rows.push(PanelRow { field, widget });
    }

    /// Converts the presentation model into display lines.
    pub fn into_lines(self) -> Vec<String> {
        self.header.into_iter().chain(self.body).chain(self.footer).collect()
    }
}
#[derive(Default)]
pub struct MenuSelection {
    pub appearance: Appearance,
    pub assistance_off: bool,
    pub save_settings_requested: bool,
    previous_appearance: Option<Appearance>,
    pub appearance_row: usize,
    dropdown: Option<dropdown::Dropdown>,
    tuning_expanded: u8,
    pub fighter_request: Option<i32>,
    pub roster: &'static [(i32, &'static str)],
    pub favorite_fighters: u128,
    pub preferences_modified: bool,
    pub recent_fighters: [Option<i32>; 4],
    pub clipboard: Option<std::sync::Arc<crate::sequence_config::Sequence>>,
    pub clipboard_fighter: Option<i32>,
    pub popup_scroll: u8,
    pub appearance_status: Option<String>,
    pub browsing_without_fighter: bool,
    binding_input: Option<(u32, ControlLayout)>,
    binding_layout: ControlLayout,
    binding_physical: u32,
    binding_pressed: u32,
    binding_previous: Option<u32>,
    binding_ready: u32,
    binding_starts_blocked: bool,
    binding_safety_jump: bool,
    binding_roles_stamp: Option<([usize; PresetSlot::COUNT], u64, bool, bool)>,
    #[cfg(test)]
    binding_roles_rebuilds: usize,
    single_jump_sources: u32,
    ledge_assist_sources: u32,
    turbo_sources: u32,
    trump_sources: u32,
    counter_sources: u32,
    l_swap_sources: u32,
    /// False selects ledge trap; true selects spacing for the physical L hold.
    l_spacing_selected: bool,
    pub builtin_consumed: u32,
    binding_sources: u32,
    recipe_sources: u32,
    pub row: MenuRow,
    /// Manual selections and the independent Auto React editor cursor.
    pub choices: [usize; PresetSlot::COUNT],
    pub auto_react: bool,
    pub held_ledge_disabled: bool,
    pub spacing_disabled: bool,
    pub combo_assist: bool,
    pub manual_assist: bool,
    pub y_fighter_kind: i32,
    pub revision: u64,
    /// Displayed values/page changed; cursor-only navigation leaves this stable.
    pub content_revision: u64,
    pub recipe_revision: u64,
    mode_editor_origin: Option<mode_editor::RuleEditorOrigin>,
    mode_rule_list: bool,
    mode_rule_cursor: usize,
    pub recipe_editing: bool,
    pub preview_slot: Option<PresetSlot>,
    pub test_result: Option<(PresetSlot, usize, u8, &'static str)>,
    // Suppress a bound physical button until release, even after its tape ends.
    button_latch: u32,
    held_binding: Option<PresetSlot>,
    pub save_requested: bool,
    pub save_all_requested: bool,
    pub delete_requested: bool,
    pub default_requested: bool,
    menu_editing_allowed: bool,
    menu_preview_disabled: bool,
    menu_preview_active: bool,
    match_visibility_pending: bool,
    catalog: Option<Box<catalog::Catalog>>,
    pub save_status: Option<String>,
    editor: Option<Box<editor::RecipeEditor>>,
    hold: HoldRepeat,
    /// Minus hides/shows the panel and never starts a gameplay tool.
    pub menu_hidden: bool,
    /// First Minus page: saved recipe selection without opening the editor.
    pub quick_menu: bool,
    /// Third page groups existing non-sequence modes and toggles.
    pub modes_menu: bool,
    /// Selected Training category: ledge, buttons, reactions, assists, or fighter.
    pub training_category: u8,
    pub active_player: u8,
    pub connected_players: u8,
    pub player_request: Option<u8>,
    pub reader_toggle_requested: bool,
    pub reader_disabled: bool,
    pub reader_unavailable: bool,
    pub telemetry_toggle_requested: bool,
    pub editor_toggle_requested: bool,
    pub telemetry_scroll: u8,
    /// Category navigation is suspended while browsing reaction rules.
    pub training_categories_active: bool,
    pub button_menu: bool,
    pub tuning: crate::config::fighter::Tuning,
    pub tuning_values: crate::config::fighter::Values,
    pub tuning_page: bool,
    /// Setting index, or COUNT plus the section index for a section header.
    pub tuning_row: usize,
    pub tuning_save_requested: bool,
    pub saved_tuning: crate::config::fighter::Tuning,
    select_pending: bool,
    pub menu_action_cursor: Option<usize>,
    navigation_blocked: u32,
    page_rows: [Option<MenuRow>; MenuSelection::TRAINING_CATEGORIES.len()],
    page_tuning_row: usize,

    /// One input-sample event. The adapter owns the shared mash toggle so it
    /// survives fighter/stock changes rather than being a fighter preset.
    pub toggle_mash: bool,
    pub idle_crouch: bool,
    pub tilt_turn: bool,
    pub auto_tech: bool,

    pub auto_shield: bool,
    /// Keep fallback dimensions in saved configurations on native layouts.
    pub native_body_available: bool,
    previous: Option<u32>,
    // Menu-held directions must be released before becoming gameplay triggers.
    pad_quarantine: u32,
    /// Physical menu controls only, independent of fighter binding reservations.
    pub navigation_consumed: u32,
    // The ledge trigger must see a release after cancellation. Other bindings
    // track their own physical sources in binding_ready.
    ledge_ready: bool,
    pub cancel_pending: bool,
}
impl MenuSelection {
    pub fn new(presets: &MenuPresets) -> Self {
        Self {
            choices: std::array::from_fn(|i| {
                let list = presets.lists[i];
                if list.options.is_empty() && list.selected == 0 {
                    PresetSlot::ALL[i].default_index(0)
                } else {
                    list.selected
                }
            }),
            auto_react: true,
            combo_assist: true,
            manual_assist: true,
            y_fighter_kind: -1,
            tilt_turn: true,
            auto_tech: false,
            menu_hidden: true,
            training_category: u8::MAX,
            ..Self::default()
        }
    }
    /// Uses the same persisted preference for both menu rendering and live input.
    pub fn damage_sticks(&self) -> [bool; 2] {
        crate::config::fighter::DAMAGE_STICKS.map(|i| self.resolved_tuning_value(i) == 1.)
    }

    pub fn set_damage_defaults(&mut self, defaults: [bool; 2]) {
        let mut changed = false;
        for (index, enabled) in crate::config::fighter::DAMAGE_STICKS.into_iter().zip(defaults) {
            let value = f32::from(enabled);
            if self.tuning_values[index] != value {
                self.tuning_values[index] = value;
                changed |= self.tuning.0[index].is_none();
            }
        }
        if changed { self.content_changed(); }
    }

    pub fn tuning_toggle(&self, row: MenuRow) -> Option<bool> {
        Self::tuning_toggle_index(row).map(|i| self.resolved_tuning_value(i) == 1.0)
    }
    fn focused_assistance_editable(&self) -> bool {
        self.row.slot().is_none()
            && self.row_visible(self.row)
    }

    fn toggle_focused_assistance(&mut self) {
        if !self.focused_assistance_editable() {
            return;
        }
        let row = self.row;
        if let Some(index) = Self::tuning_toggle_index(row) {
            let enabled = self.resolved_tuning_value(index) == 1.0;
            self.tuning.0[index] = Some(f32::from(!enabled));
            self.tuning_edited();
        } else if row == MenuRow::AutoMash {
            self.toggle_mash = true;
        } else if let Some(flag) = self.mode_flag(row) {
            *flag = !*flag;
            if matches!(row, MenuRow::HeldLedge | MenuRow::AutoSpacing) {
                self.binding_roles_stamp = None;
            }
        } else {
            return;
        }
        self.changed();
    }
    /// Returns the current settings view.
    pub fn settings(&self, presets: &MenuPresets, base: AssistSettings) -> AssistSettings {
        // Cache selected file timelines. There is no fighter-function fallback.
        let mut s = base;
        s.enabled = base.enabled || self.preview_slot.is_some();
        s.sequence_overrides = [None; PresetSlot::COUNT];
        for slot in PresetSlot::ALL {
            if slot == PresetSlot::AutoReact && self.preview_slot != Some(slot) {
                continue;
            }
            let index = self.choices[slot as usize];
            let Some(mut sequence) = self.runtime_recipe_snapshot(presets, slot, index) else {
                continue;
            };
            if sequence.reaction.active() != (slot == PresetSlot::AutoReact)
                || crate::assistance::reaction_rules::validate_response(sequence).is_err()
            {
                continue;
            }
            if !slot.is_button() {
                sequence.while_held = false;
            }
            if sequence.start_delay == 0 && choices::is_blank(&sequence) {
                continue;
            }
            s.sequence_overrides[slot as usize] = Some(sequence);
        }
        s
    }
    fn resolved_tuning_value(&self, index: usize) -> f32 {
        self.setting_value(&self.tuning, index)
    }

    pub fn setting_value(&self, tuning: &crate::config::fighter::Tuning, index: usize) -> f32 {
        tuning.value(index, self.tuning_values[index])
    }

    fn tuning_visible(&self, i: usize) -> bool {
        self.tuning.editable_number(self.y_fighter_kind, i)
    }

    /// Retain the focused row, or its header when a section is collapsed.
    fn tuning_visible_index(&self, row: usize) -> usize {
        if self.tuning_rows().any(|i| i == row) {
            return row;
        }
        let header = crate::config::fighter::COUNT + Self::tuning_section_index(row);
        self.tuning_rows().find(|&i| i == header)
            .or_else(|| self.tuning_rows().next())
            .unwrap_or(crate::config::fighter::COUNT)
    }
    /// Returns the current recipe-input validation error, if any.
    pub fn recipe_input_error(&self, presets: &MenuPresets) -> Option<String> {
        let slot = self.row.slot()?;
        let index = self.choices[slot as usize];
        let Some(sequence) = self.recipe_snapshot(presets, slot, index) else {
            return Some(if self.source(presets, slot, index).is_some() {
                "Too many expanded steps; remove a step or delay".into()
            } else {
                "Select an available recipe".into()
            });
        };
        if sequence.builtin.is_some() || sequence.mode.is_some() {
            return Some("Select an input recipe".into());
        }
        if choices::is_blank(&sequence) {
            return Some("Add an action before testing or saving".into());
        }
        crate::assistance::reaction_rules::validate_response(sequence).err()
    }
    pub fn has_edits(&self) -> bool {
        self.tuning.0 != self.saved_tuning.0
            || self.catalog.as_ref().is_some_and(|c| c.drafts.values().any(|d| (d.dirty || d.new) && !d.deleted))
            || self.editor.as_ref().is_some_and(|e| e.has_edits())
    }
    /// Checks whether the recipe differs from its saved value.
    pub fn recipe_modified(&self, slot: PresetSlot) -> bool {
        self.modified_at(slot, self.choices[slot as usize])
    }
    pub fn modified_recipes(&self, presets: &MenuPresets) -> Vec<(PresetSlot, usize)> {
        let mut changed = Vec::new();
        for slot in PresetSlot::ALL {
            for index in self.all_choices(presets, slot) {
                if self.modified_at(slot, index) { changed.push((slot, index)); }
            }
        }
        changed
    }
    fn modified_at(&self, slot: PresetSlot, index: usize) -> bool {
        self.editor.as_ref().is_some_and(|e| e.edited((slot as usize, index)))
            || self.draft(slot, index).is_some_and(|d| d.dirty)
    }
    /// Checks whether ledge assistance is currently held.
    pub fn ledge_held(&self, buttons: u32) -> bool {
        let buttons = self.native_buttons(buttons);
        let blocked = if self.menu_hidden { MAPPER_DPAD_BUTTONS | MAPPER_Y } else { MAPPER_Y };
        !self.held_ledge_disabled && !self.cancel_pending && self.ledge_ready
            && buttons & MAPPER_L != 0 && buttons & blocked == 0
    }
    /// Merely watching for a ledge option does not reserve a packet.
    pub fn reserves_automatic_modes(&self) -> bool {
        self.preview_slot.is_some()
    }
    pub fn testing_sequence(&self) -> bool {
        self.menu_preview_active && self.preview_slot.is_some()
    }

    pub fn binding_status(&self) -> &'static str {
        if self.menu_navigation() { "Menu navigation" }
        else if self.testing_sequence() { "Sequence test" }
        else if self.preview_slot.is_some() { "Custom input active" }
        else if self.binding_starts_blocked { "New presses blocked" }
        else { "Ready" }
    }

    pub fn set_fighter_browser(&mut self, browsing: bool, roster: &'static [(i32, &'static str)]) {
        if self.browsing_without_fighter == browsing { return; }
        self.browsing_without_fighter = browsing;
        self.roster = if browsing { roster } else { &[] };
        self.fighter_request = None;
        self.reset_control_focus();
        self.content_changed();
    }

    /// Physical bindings share the playback slot but never produce editor results.
    pub fn end_playback(&mut self, result: Option<(u8, &'static str)>) {
        let test = std::mem::take(&mut self.menu_preview_active);
        let Some(slot) = self.preview_slot.take() else { return };
        if test && self.preview_allowed() {
            self.test_result = result.map(|(step, reason)| (slot, self.choices[slot as usize], step, reason));
            self.content_changed();
        } else {
            self.view_changed();
        }
    }

    /// Invalidates the view without changing content, recipes, or playback state.
    pub fn view_changed(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }
    /// Invalidates content and the view without changing recipes or playback state.
    pub fn content_changed(&mut self) {
        self.content_revision = self.content_revision.wrapping_add(1);
        self.view_changed();
    }
    /// A menu change cancels any running test or held binding.
    fn changed(&mut self) {
        self.content_changed();
        self.held_binding = None;
        self.preview_slot = None;
        self.menu_preview_active = false;
        self.cancel_pending = true;
        // Binding changes require a Y release before the new mode can run.
    }
    /// Recipe data changed: caches keyed on `recipe_revision` must rebuild.
    fn bump_recipes(&mut self) {
        self.test_result = None;
        self.recipe_revision = self.recipe_revision.wrapping_add(1);
    }
    fn tuning_edited(&mut self) {
        self.bump_recipes();
        // Compare the overrides, not just effective values. An explicit value
        // equal to the default is still a change if the saved field was unset.
        self.save_status = (self.tuning.0 != self.saved_tuning.0)
            .then(|| "Unsaved fighter settings".into());
    }

    fn recipes_edited(&mut self, status: &str) {
        self.bump_recipes();
        self.save_status = Some(if matches!(status, "Unsaved sequence" | "Pasted sequence") && !self.has_edits() {
            "Saved steps restored".into()
        } else { status.into() });
    }
    /// Closes the recipe catalog and returns to the previous view.
    fn close_catalog(&mut self) {
        if let Some(catalog) = self.catalog.as_mut() {
            catalog.close();
        }
    }
    /// Closes the active editor command state.
    fn close_editor_commands(&mut self) {
        if let Some(editor) = self.editor.as_mut() {
            editor.close_commands();
        }
    }
    /// Closes the active tools view.
    fn close_tools(&mut self) {
        self.close_editor_commands();
        self.close_catalog();
    }
    /// One-shot menu requests live for a single input sample.
    fn clear_requests(&mut self) {
        self.save_settings_requested = false;
        self.save_requested = false;
        self.delete_requested = false;
        self.default_requested = false;
        self.tuning_save_requested = false;
        self.save_all_requested = false;
        self.player_request = None;
        self.reader_toggle_requested = false;
        self.telemetry_toggle_requested = false;
        self.editor_toggle_requested = false;
    }

    /// Keep session choices across a live document replacement. Bindings and
    /// tuning come from the new document. Held inputs must be sampled again.
    pub fn restore_after_reload(&mut self, old: &mut Self) {
        self.tuning_values = old.tuning_values;
        self.native_body_available = old.native_body_available;
        self.auto_tech = old.auto_tech;
        self.auto_react = old.auto_react;
        self.auto_shield = old.auto_shield;
        self.combo_assist = old.combo_assist;
        self.manual_assist = old.manual_assist;
        self.idle_crouch = old.idle_crouch;
        self.tilt_turn = old.tilt_turn;
        self.held_ledge_disabled = old.held_ledge_disabled;
        self.spacing_disabled = old.spacing_disabled;
        self.clipboard = old.clipboard.take();
        self.clipboard_fighter = old.clipboard_fighter;
        self.reset_inputs();
        self.l_spacing_selected = old.l_spacing_selected;
        self.menu_hidden = old.menu_hidden;
        self.set_training_category(old.current_page());
    }

    /// Resets the inputs.
    pub fn reset_inputs(&mut self) {
        self.reset_control_focus();
        self.fighter_request = None;
        self.popup_scroll = 0;
        self.navigation_blocked = 0;
        self.menu_preview_active = false;
        self.l_spacing_selected = false;
        self.binding_roles_stamp = None;
        self.park_rename();
        self.restore_mode_choices();
        self.tuning_page = false;
        self.close_tools();
        self.clear_requests();
        self.preview_slot = None;
        self.held_binding = None;
        self.button_latch = 0;
        self.recipe_editing = false;
        self.previous = None;
        self.binding_previous = None;
        self.binding_ready = 0;
        self.binding_input = None;
        self.binding_safety_jump = false;
        self.binding_starts_blocked = false;
        self.navigation_consumed = 0;
        self.pad_quarantine = MAPPER_DPAD_BUTTONS | MAPPER_X;
        self.cancel_actions();
    }
    /// Observe real releases while another tool owns input. Do not navigate,
    /// toggle mash, consume buttons or run an assist during passthrough.
    /// Remember held directions too, so resuming cannot synthesize a menu tap.
    pub fn observe_passthrough(&mut self, buttons: u32) {
        self.observe_physical_passthrough(buttons, self.binding_layout);
    }
    /// Observes the physical passthrough.
    pub fn observe_physical_passthrough(&mut self, physical: u32, layout: ControlLayout) {
        self.select_pending = false;
        let buttons = layout.policy_buttons(physical);
        self.binding_layout = layout;
        self.binding_physical = physical;
        self.binding_pressed = 0;
        self.binding_previous = Some(physical);
        self.binding_ready |= !physical & bindings::BUTTON_MASK;
        self.button_latch &= physical;
        self.held_binding = None;
        self.preview_slot = None;
        self.hold.reset();
        self.previous = Some(buttons);
        self.pad_quarantine &= physical;
        self.ledge_ready |= buttons & MAPPER_L == 0;
    }
    /// Keep real edge history while a visible editor waits for its save worker.
    /// Do not accumulate invisible edits or replay a held Save on completion.
    /// First-frame battle defaults and hidden controls still take their normal path.
    pub fn waits_for_save(&self, busy: bool) -> bool {
        busy && !self.match_visibility_pending && !self.menu_hidden
    }
    /// Closing with Minus owns L and prior navigation through release.
    /// A shoulder first pressed on that poll was never a page command.
    fn retain_navigation(&mut self, closing: bool) {
        let keys = if closing { NAVIGATION_KEYS & !(MAPPER_ZL | MAPPER_ZR) } else { NAVIGATION_KEYS };
        self.pad_quarantine |= self.binding_physical & keys;
    }

    /// Waits for the pending save operation to complete.
    pub fn wait_for_save(&mut self, buttons: u32) -> u32 {
        let close = !self.menu_hidden
            && menu_toggle_pressed(buttons, buttons & !self.previous.unwrap_or(buttons));
        let (physical, layout) = self.binding_input.take().unwrap_or((buttons, self.binding_layout));
        let navigating = !self.menu_hidden && physical & MAPPER_L != 0;
        let cancel_pending = self.preview_slot.is_some() || self.held_binding.is_some();
        let prior = self.pad_quarantine;
        let minus = (physical | self.binding_physical) & MAPPER_MINUS;
        self.observe_physical_passthrough(physical, layout);
        if navigating {
            self.retain_navigation(close);
            self.navigation_blocked |= physical & MAPPER_DPAD_BUTTONS;
        }
        if close {
            self.reset_control_focus();
            self.menu_hidden = true;
            self.view_changed();
        }
        self.menu_preview_active = false;
        self.cancel_pending = cancel_pending;
        self.toggle_mash = false;
        self.clear_requests();
        // Keep held navigation and assigned recipes out of gameplay even
        // when L is released while the save worker is still busy.
        let bindings = if self.assistance_off { 0 } else { self.button_latch | self.recipe_sources };
        self.navigation_consumed = minus | ((prior | self.pad_quarantine) & NAVIGATION_KEYS);
        self.navigation_consumed | (physical & (self.pad_quarantine | bindings))
    }
    /// A momentary Training save/load may resume held-L practice, never Y.
    pub fn resume_training_ledge_hold(&mut self) {
        self.ledge_ready = true;
    }
    /// Combat cancellation must not erase menu press history during entry,
    /// death or respawn: saved choices remain editable in those phases.
    pub fn cancel_actions(&mut self) {
        self.held_binding = None;
        self.ledge_ready = false;
        self.cancel_pending = true;
    }
    /// Builds the requested display representation.
    pub fn show(&mut self) {
        self.training_category = u8::MAX;
        self.training_categories_active = false;
        self.tuning_page = false;
        self.menu_hidden = false;
        self.quick_menu = false;
        self.modes_menu = false;
        if self.row.slot().is_none() {
            self.row = MenuRow::Neutral;
        }
        self.content_changed();
    }
    /// Builds the display for the available assistance modes.
    pub fn show_modes(&mut self) {
        self.show();
        self.modes_menu = true;
        self.recipe_editing = false;
        self.row = MenuRow::AutoReact;
    }
    /// Builds the quick-settings display.
    pub fn show_quick(&mut self) {
        if self.mode_editor_origin.is_some() && !self.mode_rule_list {
            self.recipe_editing = false;
            self.mode_rule_list = true;
            self.close_tools();
            self.changed();
            return;
        }
        if self.restore_mode_choices().is_some() {
            self.close_tools();
            self.changed();
            return;
        }
        self.tuning_page = false;
        self.close_tools();
        self.button_menu = self.row.slot().is_some_and(|s| s.is_button());
        self.menu_hidden = false;
        self.quick_menu = true;
        self.modes_menu = false;
        self.recipe_editing = false;
        if !Self::QUICK_ROWS.contains(&self.row) {
            self.row = MenuRow::Neutral;
        }
        self.content_changed();
    }
    /// Resolve the new battle's visibility on its first scene-aware input.
    /// Every battle starts with the menu hidden; Minus opens it.
    pub fn begin_match(&mut self) {
        // Restore temporary rule choices before setting the new battle's page.
        self.reset_inputs();
        self.training_category = u8::MAX;
        self.training_categories_active = false;
        self.menu_hidden = true;
        self.match_visibility_pending = true;
        self.button_menu = false;
        self.quick_menu = false;
        self.modes_menu = false;
        self.row = MenuRow::Neutral;
        self.content_changed();
    }
}

/// Visit each candidate once, wrapping back to the starting point last.
fn cycle_indices(mut index: usize, count: usize, forward: bool) -> impl Iterator<Item = usize> {
    (0..count).map(move |_| {
        index = cycle(index, count, forward);
        index
    })
}

fn cycle(index: usize, count: usize, forward: bool) -> usize {
    if count == 0 {
        return 0;
    }
    let index = index % count;
    if forward {
        (index + 1) % count
    } else {
        (index + count - 1) % count
    }
}

#[cfg(test)]
use tests::select_menu_action;

#[cfg(test)]
#[path = "../tests/unit/settings_menu_auto_spacing.rs"]
mod auto_spacing_tests;

#[cfg(test)]
#[path = "../tests/unit/settings_menu.rs"]
mod tests;

#[cfg(test)]
#[path = "../tests/unit/settings_menu_maintenance.rs"]
mod maintenance_tests;
