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
use crate::fighters::fighter_profiles::presets::MenuPresets;
use crate::fighters::fighter_profiles::presets::PresetSlot;
use crate::manual_controls::{DPAD_LEFT, DPAD_RIGHT, DPAD_SIDES, DPAD_UP};
use crate::policies::ledge_trap::DPAD_DOWN;
use crate::shared::native_input::ControlLayout;
use crate::shared::native_input::MAPPER_A;
use crate::shared::native_input::MAPPER_B;
use crate::shared::native_input::MAPPER_DPAD_BUTTONS;
use crate::shared::native_input::MAPPER_L;
use crate::shared::native_input::MAPPER_MINUS;
use crate::shared::native_input::MAPPER_PLUS;
use crate::shared::native_input::MAPPER_R;
use crate::shared::native_input::MAPPER_X;
use crate::shared::native_input::MAPPER_Y;
use crate::shared::native_input::MAPPER_ZL;
use crate::shared::native_input::MAPPER_ZR;
pub use appearance::{Appearance, ThemeScheme, THEMES};
pub use choices::Choice;
pub use editor::{action_presets, RecipeField};

/// `MENU_STICK_CLICK` is a configuration value used by the Smash runtime.
pub const MENU_STICK_CLICK: u32 = 1 << 17; // Physical right-stick click (R3).
/// `MENU_L3` is a configuration value used by the Smash runtime.
pub const MENU_L3: u32 = 1 << 16; // L3 is a menu control only while the menu is visible.
/// `MENU_TOGGLE_CHORD` is a configuration value used by the Smash runtime.
pub const MENU_TOGGLE_CHORD: u32 = MAPPER_MINUS;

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
/// Shared by every menu surface so the editor, catalog and selector all repeat
/// at the same cadence.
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
        if direction == 0 || self.direction != direction {
            *self = Self {
                direction,
                ticks: 0,
            };
            return false;
        }
        self.ticks = self.ticks.saturating_add(1);
        let ticks = self.ticks;
        let interval = if ticks >= MENU_REPEAT_FAST_MODE_TICKS {
            MENU_REPEAT_FAST_INTERVAL_TICKS
        } else {
            MENU_REPEAT_SLOW_INTERVAL_TICKS
        };
        ticks >= MENU_REPEAT_INITIAL_DELAY_TICKS
            && (ticks - MENU_REPEAT_INITIAL_DELAY_TICKS).is_multiple_of(interval)
    }
}

/// Checks whether the monitor-button chord is present in the input sample.
/// Checks whether the monitor buttons are pressed together.
pub fn monitor_chord(buttons: u32) -> bool {
    let mask = MAPPER_L | DPAD_DOWN | MENU_STICK_CLICK;
    buttons & mask == mask
}
/// Checks whether the configured menu-toggle chord was newly pressed.
/// Checks whether the menu-toggle buttons were just pressed.
pub fn menu_toggle_pressed(held: u32, pressed: u32) -> bool {
    held & MAPPER_PLUS == 0 && pressed & MAPPER_MINUS != 0
}

/// Only the dedicated L trigger bypasses menu consumption for readiness.
/// Bound D-pad/X/Y inputs must not also reach legacy shortcut observers.
pub fn observation_buttons(physical: u32, consumed: u32) -> u32 {
    physical & !(consumed & !MAPPER_L)
}

/// Available `MenuRow` choices for the Smash assistance menu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MenuRow {
    #[default]
    /// `Neutral` option in the `MenuRow` Smash policy state.
    Neutral,
    /// `Jump` option in the `MenuRow` Smash policy state.
    Jump,
    /// `Roll` option in the `MenuRow` Smash policy state.
    Roll,
    /// `Attack` option in the `MenuRow` Smash policy state.
    Attack,
    /// `Drop` option in the `MenuRow` Smash policy state.
    Drop,
    /// `XSequence` option in the `MenuRow` Smash policy state.
    XSequence,
    /// `YSequence` option in the `MenuRow` Smash policy state.
    YSequence,
    /// `DpadUp` option in the `MenuRow` Smash policy state.
    DpadUp,
    /// `DpadDown` option in the `MenuRow` Smash policy state.
    DpadDown,
    /// `DpadLeft` option in the `MenuRow` Smash policy state.
    DpadLeft,
    /// `DpadRight` option in the `MenuRow` Smash policy state.
    DpadRight,
    /// `AutoMash` option in the `MenuRow` Smash policy state.
    AutoMash,
    /// `IdleCrouch` option in the `MenuRow` Smash policy state.
    IdleCrouch,
    /// `TiltTurn` option in the `MenuRow` Smash policy state.
    TiltTurn,
    /// `GrabDodge` option in the `MenuRow` Smash policy state.
    GrabDodge,
    /// `AutoTech` option in the `MenuRow` Smash policy state.
    AutoTech,
    /// `OutOfShield` option in the `MenuRow` Smash policy state.
    OutOfShield = 20,
    /// `RollRules` option in the `MenuRow` Smash policy state.
    RollRules = 30,
    /// `FighterSettings` option in the `MenuRow` Smash policy state.
    FighterSettings,
    /// `L3Sequence` option in the `MenuRow` Smash policy state.
    L3Sequence,
    /// `R3Sequence` option in the `MenuRow` Smash policy state.
    R3Sequence,
    /// `AutoReflect` option in the `MenuRow` Smash policy state.
    AutoReflect,
    /// Shared manual movement cap for held L modes.
    AutoWalk,
    /// Experimental launch DI.
    AutoDi,
    /// Experimental hitstop SDI.
    AutoSdi,
    AutoShield,
    CounterAim = 42,
    HeldLedge,
    AutoSpacing,
    AutoCounter,
    ComboAssist = 48,
    ManualAssist,
}
impl MenuRow {
    /// Returns the selected recipe slot.
    pub fn slot(self) -> Option<PresetSlot> {
        match self {
            Self::Neutral => Some(PresetSlot::Neutral),
            Self::Jump => Some(PresetSlot::Jump),
            Self::Roll => Some(PresetSlot::Roll),
            Self::Attack => Some(PresetSlot::Attack),
            Self::Drop => Some(PresetSlot::Drop),
            Self::XSequence => Some(PresetSlot::X),
            Self::YSequence => Some(PresetSlot::Y),
            Self::DpadUp => Some(PresetSlot::DpadUp),
            Self::DpadDown => Some(PresetSlot::DpadDown),
            Self::DpadLeft => Some(PresetSlot::DpadLeft),
            Self::DpadRight => Some(PresetSlot::DpadRight),
            Self::L3Sequence => Some(PresetSlot::L3),
            Self::R3Sequence => Some(PresetSlot::R3),
            _ => None,
        }
    }
    /// Returns the display label for the value.
    pub fn label(self) -> &'static str {
        match self {
            Self::Neutral => "Neutral",
            Self::Jump => "Jump",
            Self::Roll => "Roll",
            Self::Attack => "Attack",
            Self::Drop => "Drop",
            Self::XSequence => "X button",
            Self::YSequence => "Y button",
            Self::DpadUp => "D-pad Up",
            Self::DpadDown => "D-pad Down",
            Self::DpadLeft => "D-pad Left",
            Self::DpadRight => "D-pad Right",
            Self::L3Sequence => "L3 button",
            Self::R3Sequence => "R3 button",
            Self::RollRules => "Auto react / roll read",
            Self::HeldLedge => "Ledge trap (hold L)",
            Self::AutoSpacing => "Spacing (hold L)",
            Self::AutoCounter => "Counter bindings",
            Self::ComboAssist => "Combo follow-ups",
            Self::ManualAssist => "Manual tools",
            Self::FighterSettings => "Fighter settings",
            Self::AutoMash => "Auto-mash",
            Self::IdleCrouch => "Idle crouch",
            Self::TiltTurn => "Auto Tilt",
            Self::GrabDodge => "Dodge incoming grabs",
            Self::AutoTech => "Auto-tech",
            Self::OutOfShield => "Out of shield",
            Self::AutoReflect => "Auto-reflect",
            Self::AutoShield => "Auto-shield",
            Self::AutoWalk => "Auto Walk",
            Self::CounterAim => "Aim confirmed counter",
            Self::AutoDi => "Auto DI (experimental)",
            Self::AutoSdi => "Auto SDI (experimental)",
        }
    }
}
/// Presentation semantics independent of display wording and native UI types.
#[derive(Clone, Debug, PartialEq)]
pub enum PanelWidget {
    Text,
    Field {
        label: String,
        value: String,
    },
    Choice {
        label: String,
        value: String,
    },
    Toggle {
        label: String,
        enabled: bool,
    },
    Action {
        label: String,
    },
    Meter {
        label: String,
        fraction: f32,
        value: String,
    },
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

    pub(super) fn push_field(
        &mut self,
        text: String,
        field: Option<PanelField>,
        widget: PanelWidget,
    ) {
        while self.rows.len() < self.body.len() {
            self.rows.push(PanelRow {
                field: None,
                widget: PanelWidget::Text,
            });
        }
        self.body.push(text);
        self.rows.push(PanelRow { field, widget });
    }

    /// Converts the presentation model into display lines.
    pub fn into_lines(self) -> Vec<String> {
        self.header
            .into_iter()
            .chain(self.body)
            .chain(self.footer)
            .collect()
    }
}
/// Runtime Smash data carried by `MenuSelection`.
#[derive(Default)]
pub struct MenuSelection {
    pub appearance: Appearance,
    previous_appearance: Option<Appearance>,
    pub appearance_row: usize,
    dropdown: Option<dropdown::Dropdown>,
    tuning_expanded: u8,
    pub fighter_request: Option<i32>,
    pub roster: &'static [(i32, &'static str)],
    pub recent_fighters: [Option<i32>; 4],
    pub clipboard: Option<std::sync::Arc<crate::sequence_config::Sequence>>,
    pub clipboard_fighter: Option<i32>,
    pub popup_scroll: u8,
    pub appearance_status: Option<String>,
    pub appearance_save_requested: bool,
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
    l_swap_sources: u32,
    /// False selects ledge trap; true selects spacing for the physical L hold.
    l_spacing_selected: bool,
    counter_sources: u32,
    counter_toggle_sources: u32,
    counter_toggled: bool,
    pub builtin_consumed: u32,
    binding_sources: u32,
    recipe_sources: u32,
    pub row: MenuRow,
    /// Stable indices into five ledge lists and two manual-button lists.
    pub choices: [usize; PresetSlot::COUNT],
    pub roll_rules: bool,
    pub held_ledge_disabled: bool,
    pub spacing_disabled: bool,
    pub counter_disabled: bool,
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
    pub battle_log_section: usize,
    pub battle_log_scroll: u8,
    /// Category navigation is suspended while browsing reaction rules.
    pub training_categories_active: bool,
    pub button_menu: bool,
    pub tuning: crate::fighters::fighter_tuning::Tuning,
    pub tuning_values: crate::fighters::fighter_tuning::Values,
    pub tuning_page: bool,
    /// Setting index, or COUNT plus the section index for a section header.
    pub tuning_row: usize,
    pub tuning_save_requested: bool,
    pub saved_tuning: crate::fighters::fighter_tuning::Tuning,
    select_pending: bool,
    pub menu_action_cursor: Option<usize>,
    navigation_blocked: u32,
    page_rows: [Option<MenuRow>; 6],
    page_tuning_row: usize,

    pub out_of_shield: bool,
    /// One input-sample event. The adapter owns the shared mash toggle so it
    /// survives fighter/stock changes rather than being a fighter preset.
    pub toggle_mash: bool,
    pub idle_crouch: bool,
    pub tilt_turn: bool,
    pub grab_dodge: bool,
    pub auto_tech: bool,
    pub auto_reflect: bool,

    pub auto_shield: bool,
    pub reflect_unavailable: bool,
    previous: Option<u32>,
    // Menu-held directions must be released before becoming gameplay triggers.
    pad_quarantine: u32,
    passthrough_directions: u32,
    // A held button must be released after reset/config changes before it can
    // control an assist. Unowned gameplay input remains physical.
    trigger_ready: u32,
    pub cancel_pending: bool,
}
impl MenuSelection {
    /// Constructs a new value with the type’s initial state.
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
            roll_rules: true,
            combo_assist: true,
            manual_assist: true,
            y_fighter_kind: crate::fighters::fighter_kinds::KIRBY,
            idle_crouch: true,
            tilt_turn: true,
            auto_tech: false,
            grab_dodge: true,
            out_of_shield: true,
            menu_hidden: true,
            training_category: u8::MAX,
            ..Self::default()
        }
    }
    /// The on/off setting a mode row toggles; Auto-mash is an event, not a flag.
    fn mode_flag(&mut self, row: MenuRow) -> Option<&mut bool> {
        Some(match row {
            MenuRow::RollRules => &mut self.roll_rules,
            MenuRow::HeldLedge => &mut self.held_ledge_disabled,
            MenuRow::AutoSpacing => &mut self.spacing_disabled,
            MenuRow::AutoCounter => &mut self.counter_disabled,
            MenuRow::ComboAssist => &mut self.combo_assist,
            MenuRow::ManualAssist => &mut self.manual_assist,
            MenuRow::AutoTech => &mut self.auto_tech,
            MenuRow::AutoReflect => &mut self.auto_reflect,
            MenuRow::AutoShield => &mut self.auto_shield,
            MenuRow::IdleCrouch => &mut self.idle_crouch,
            MenuRow::TiltTurn => &mut self.tilt_turn,
            MenuRow::OutOfShield => &mut self.out_of_shield,
            MenuRow::GrabDodge => &mut self.grab_dodge,
            _ => return None,
        })
    }
    pub fn auto_shield_active(&self, ledge_active: bool, ledge_shield: bool) -> bool {
        self.auto_shield || ledge_active && ledge_shield
    }

    /// Uses the same persisted preference for both menu rendering and live input.
    pub fn damage_sticks(&self) -> [bool; 2] {
        [
            crate::fighters::fighter_tuning::AUTO_DI_DEFAULT,
            crate::fighters::fighter_tuning::AUTO_SDI_DEFAULT,
        ]
        .map(|i| self.tuning.0[i].unwrap_or(self.tuning_values[i]) == 1.0)
    }
    pub fn tuning_toggle_index(row: MenuRow) -> Option<usize> {
        use crate::fighters::fighter_tuning::*;
        Some(match row {
            MenuRow::AutoWalk => AUTO_WALK_DEFAULT,
            MenuRow::AutoDi => AUTO_DI_DEFAULT,
            MenuRow::AutoSdi => AUTO_SDI_DEFAULT,
            MenuRow::CounterAim => COUNTER_AIM_AFTER_ACTIVATION,
            _ => return None,
        })
    }
    pub fn tuning_toggle(&self, row: MenuRow) -> Option<bool> {
        Self::tuning_toggle_index(row)
            .map(|i| self.tuning.0[i].unwrap_or(self.tuning_values[i]) == 1.0)
    }
    fn focused_assistance_editable(&self) -> bool {
        self.row.slot().is_none()
            && (self.row != MenuRow::AutoReflect || !self.reflect_unavailable)
            && self.row_visible(self.row)
    }

    fn toggle_focused_assistance(&mut self) {
        if !self.focused_assistance_editable() {
            return;
        }
        let row = self.row;
        if let Some(index) = Self::tuning_toggle_index(row) {
            let enabled = self.tuning.0[index].unwrap_or(self.tuning_values[index]) == 1.0;
            self.tuning.0[index] = Some(f32::from(!enabled));
            self.recipes_edited("Unsaved fighter settings");
        } else if row == MenuRow::AutoMash {
            self.toggle_mash = true;
        } else if let Some(flag) = self.mode_flag(row) {
            *flag = !*flag;
            match row {
                MenuRow::HeldLedge | MenuRow::AutoSpacing => self.binding_roles_stamp = None,
                MenuRow::AutoCounter => {
                    self.counter_toggled = false;
                    self.binding_roles_stamp = None;
                }
                _ => {}
            }
        } else {
            return;
        }
        self.changed();
    }
    /// Returns the current settings view.
    pub fn settings(&self, presets: &MenuPresets, base: AssistSettings) -> AssistSettings {
        // Cache selected file timelines. There is no fighter-function fallback.
        let mut s = self.tuning.apply(base);
        s.enabled = base.enabled || self.preview_slot.is_some();
        s.sequence_overrides = [None; PresetSlot::COUNT];
        s.response_choices = [None; PresetSlot::COUNT];
        for slot in PresetSlot::ALL {
            let index = if (self.menu_preview_active || !slot.is_button()) && self.preview_slot == Some(slot) {
                self.choices[slot as usize]
            } else {
                self.runtime_choice_index(slot)
            };
            let Some(mut sequence) = self.runtime_recipe_snapshot(presets, slot, index) else {
                continue;
            };
            if sequence.reaction.active() && self.preview_slot != Some(slot)
                || crate::policies::reaction_rules::validate_response(sequence).is_err()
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
            s.response_choices[slot as usize] = Some(index);
        }
        s
    }
    fn resolved_tuning_value(&self, index: usize) -> f32 {
        self.setting_value(&self.tuning, index)
    }

    pub fn setting_value(&self, tuning: &crate::fighters::fighter_tuning::Tuning, index: usize) -> f32 {
        use crate::fighters::fighter_tuning::{AUTO_GRAB_CLOSE, GRAB_RANGE};
        if index == AUTO_GRAB_CLOSE {
            tuning.auto_grab_range(self.y_fighter_kind, self.tuning_values[GRAB_RANGE])
        } else {
            tuning.value(index, self.tuning_values[index])
        }
    }

    /// Checks whether the tuning section is visible.
    fn tuning_visible(&self, i: usize) -> bool {
        i < crate::fighters::fighter_tuning::COUNT && self.setting_available(i)
    }
    fn setting_available(&self, i: usize) -> bool {
        use crate::fighters::fighter_tuning::{Tuning, REFLECT_DEFAULT, REFLECT_HALF_DEPTH};
        Tuning::visible(self.y_fighter_kind, i)
            && !Tuning::is_bool(i)
            && (!(REFLECT_DEFAULT..=REFLECT_HALF_DEPTH).contains(&i)
                || !self.reflect_unavailable && self.tuning.0[REFLECT_DEFAULT].is_some())
    }
    /// Retain the focused row, or its header when a section is collapsed.
    fn tuning_visible_index(&self, row: usize) -> usize {
        if self.tuning_rows().any(|i| i == row) {
            return row;
        }
        let header = crate::fighters::fighter_tuning::COUNT + Self::tuning_section_index(row);
        self.tuning_rows().find(|&i| i == header)
            .or_else(|| self.tuning_rows().next())
            .unwrap_or(crate::fighters::fighter_tuning::COUNT)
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
        crate::policies::reaction_rules::validate_response(sequence).err()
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
        self.editor
            .as_ref()
            .is_some_and(|e| e.edited((slot as usize, index)))
            || self.draft(slot, index).is_some_and(|d| d.dirty)
    }
    /// Checks whether ledge assistance is currently held.
    pub fn ledge_held(&self, buttons: u32) -> bool {
        let buttons = self.native_buttons(buttons)
            & if self.menu_navigation() {
                !MAPPER_DPAD_BUTTONS
            } else {
                u32::MAX
            };
        let blocked = if self.menu_hidden {
            MAPPER_DPAD_BUTTONS | MAPPER_Y
        } else if self.menu_navigation() {
            0
        } else {
            MAPPER_Y
        };
        !self.held_ledge_disabled
            && !self.cancel_pending
            && buttons & self.trigger_ready & MAPPER_L != 0
            && (!self.menu_navigation() || buttons & MAPPER_DPAD_BUTTONS == 0)
            && buttons & blocked == 0
    }
    /// Merely watching for a ledge option or a counter does not reserve a packet.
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
        self.dropdown = None;
        self.menu_action_cursor = None;
        self.select_pending = false;
        self.hold.reset();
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
    /// Checks whether any recipe edits are pending.
    fn recipes_edited(&mut self, status: &str) {
        self.bump_recipes();
        self.save_status = Some(status.into());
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
    /// One-shot save/delete/default requests live for a single input sample.
    fn clear_requests(&mut self) {
        self.save_requested = false;
        self.delete_requested = false;
        self.default_requested = false;
        self.tuning_save_requested = false;
    }

    /// Resets the inputs.
    pub fn reset_inputs(&mut self) {
        self.dropdown = None;
        self.fighter_request = None;
        self.popup_scroll = 0;
        self.select_pending = false;
        self.menu_action_cursor = None;
        self.navigation_blocked = 0;
        self.menu_preview_active = false;
        self.l_spacing_selected = false;
        self.binding_roles_stamp = None;
        self.counter_toggled = false;
        self.restore_mode_choices();
        self.tuning_page = false;
        self.close_tools();
        self.clear_requests();
        self.preview_slot = None;
        self.held_binding = None;
        self.button_latch = 0;
        self.recipe_editing = false;
        self.hold.reset();
        self.previous = None;
        self.binding_previous = None;
        self.binding_ready = 0;
        self.binding_input = None;
        self.binding_safety_jump = false;
        self.binding_starts_blocked = false;
        self.pad_quarantine = MAPPER_DPAD_BUTTONS | MAPPER_X;
        self.cancel_actions();
    }
    /// Observe real releases while another tool owns input. Do not navigate,
    /// toggle mash, consume buttons or run an assist during passthrough.
    /// Remember held directions too, so resuming cannot synthesize a menu tap.
    pub fn observe_passthrough(&mut self, buttons: u32) {
        self.observe_physical_passthrough(
            buttons,
            self.binding_layout,
        );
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
        self.passthrough_directions = buttons & MAPPER_DPAD_BUTTONS;
        self.trigger_ready |= !buttons & (MAPPER_L | bindings::BUTTON_MASK);
    }
    /// Keep real edge history while a visible editor waits for its save worker.
    /// Do not accumulate invisible edits or replay a held Save on completion.
    /// First-frame battle defaults and hidden controls still take their normal path.
    pub fn waits_for_save(&self, busy: bool) -> bool {
        busy && !self.match_visibility_pending && !self.menu_hidden
    }
    /// Waits for the pending save operation to complete.
    pub fn wait_for_save(&mut self, buttons: u32) -> u32 {
        let close = !self.menu_hidden
            && menu_toggle_pressed(buttons, buttons & !self.previous.unwrap_or(buttons));
        let (physical, layout) = self.binding_input.take().unwrap_or_else(|| {
            (buttons, self.binding_layout)
        });
        let navigating = !self.menu_hidden && physical & MAPPER_L != 0;
        let cancel_pending = self.preview_slot.is_some() || self.held_binding.is_some();
        self.observe_physical_passthrough(physical, layout);
        if navigating {
            self.pad_quarantine |= physical
                & (MAPPER_DPAD_BUTTONS | MENU_STICK_CLICK | MAPPER_ZL | MAPPER_ZR);
            self.navigation_blocked |= physical & MAPPER_DPAD_BUTTONS;
        }
        if close {
            self.menu_hidden = true;
            self.view_changed();
        }
        self.menu_preview_active = false;
        self.cancel_pending = cancel_pending;
        self.toggle_mash = false;
        self.clear_requests();
        // Keep held navigation and assigned recipes out of gameplay even
        // when L is released while the save worker is still busy.
        physical & (MAPPER_MINUS | self.pad_quarantine | self.button_latch
            | self.recipe_sources | if navigating { MAPPER_L } else { 0 })
    }
    /// A momentary Training save/load may resume held-L practice, never Y.
    pub fn resume_training_ledge_hold(&mut self) {
        self.trigger_ready |= MAPPER_L;
    }
    /// Combat cancellation must not erase menu press history during entry,
    /// death or respawn: saved choices remain editable in those phases.
    pub fn cancel_actions(&mut self) {
        self.held_binding = None;
        self.trigger_ready = 0;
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
        self.row = MenuRow::RollRules;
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
/// Advances the selected choice to the next value.
/// Moves to the next choice.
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
