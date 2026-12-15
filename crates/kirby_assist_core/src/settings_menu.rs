//! Shared in-memory menu state for manual recipes, assist switches and bindings.
//!
//! Minus opens ledge home or closes the current page. Actual Training scenes
//! permit editing/testing and explicit save requests; other battle scenes keep
//! selection and assist controls without recipe editing or persistence. Navigation returns
//! a consumed-button mask so menu commands do not leak into gameplay.
//!
//! A selection, edit or mode toggle is session state, not an automatic disk
//! write. The live adapter consumes explicit save requests and owns the worker,
//! backups and catalog publication. Private editor/catalog modules remain private;
//! tests are included from `tests/unit` under their owning modules.
#[path = "settings_menu/appearance.rs"]
mod appearance;
#[cfg(test)]
#[path = "../tests/unit/settings_menu_bindings.rs"]
mod binding_tests;
#[path = "settings_menu/bindings.rs"]
mod bindings;
#[cfg(test)]
#[path = "../tests/unit/settings_menu_buttons.rs"]
mod button_tests;
#[path = "settings_menu/catalog.rs"]
mod catalog;
#[path = "settings_menu/choices.rs"]
mod choices;
#[path = "settings_menu/editor.rs"]
mod editor;
#[path = "settings_menu/input.rs"]
mod input;
#[path = "settings_menu/mode_editor.rs"]
mod mode_editor;
#[path = "settings_menu/pages.rs"]
mod pages;
#[path = "settings_menu/panel.rs"]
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
pub use appearance::Appearance;
pub use choices::Choice;
pub use editor::RecipeField;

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
    /// `AutoLedge` option in the `MenuRow` Smash policy state.
    AutoLedge = 19,
    /// `OutOfShield` option in the `MenuRow` Smash policy state.
    OutOfShield,
    /// `ButtonsPage` option in the `MenuRow` Smash policy state.
    ButtonsPage = 27,
    /// `ModesPage` option in the `MenuRow` Smash policy state.
    ModesPage,
    /// `LedgePage` option in the `MenuRow` Smash policy state.
    LedgePage,
    /// `RollRules` option in the `MenuRow` Smash policy state.
    RollRules,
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
    TiltTurnDown,
    TiltTurnForward,
    TiltTurnUp,
    CounterAim,
    HeldLedge,
    AutoSpacing,
    AutoCounter,
    AutoParry,
    ShieldBackup,
    FastestPunish,
    AutoGrab,
    ComboAssist,
    ManualAssist,
}
impl MenuRow {
    /// `ALL` is a configuration value used by the Smash runtime.
    pub const ALL: [Self; 43] = [
        Self::Neutral,
        Self::Jump,
        Self::Roll,
        Self::Attack,
        Self::Drop,
        Self::XSequence,
        Self::YSequence,
        Self::DpadUp,
        Self::DpadDown,
        Self::DpadLeft,
        Self::DpadRight,
        Self::AutoMash,
        Self::IdleCrouch,
        Self::TiltTurn,
        Self::GrabDodge,
        Self::AutoTech,
        Self::AutoLedge,
        Self::OutOfShield,
        Self::ButtonsPage,
        Self::ModesPage,
        Self::LedgePage,
        Self::RollRules,
        Self::FighterSettings,
        Self::L3Sequence,
        Self::R3Sequence,
        Self::AutoReflect,
        Self::AutoWalk,
        Self::AutoDi,
        Self::AutoSdi,
        Self::AutoShield,
        Self::TiltTurnDown,
        Self::TiltTurnForward,
        Self::TiltTurnUp,
        Self::CounterAim,
        Self::HeldLedge,
        Self::AutoSpacing,
        Self::AutoCounter,
        Self::AutoParry,
        Self::ShieldBackup,
        Self::FastestPunish,
        Self::AutoGrab,
        Self::ComboAssist,
        Self::ManualAssist,
    ];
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
            Self::AutoParry => "Parry (auto-shield)",
            Self::ShieldBackup => "Shield backup",
            Self::FastestPunish => "Fastest punish",
            Self::ComboAssist => "Combo follow-ups",
            Self::ManualAssist => "Manual tools",
            Self::FighterSettings => "Fighter settings",
            Self::AutoMash => "Auto-mash",
            Self::IdleCrouch => "Idle crouch",
            Self::TiltTurn => "Tilt face",
            Self::GrabDodge => "Dodge incoming grabs",
            Self::AutoTech => "Auto-tech",
            Self::AutoLedge => "Ledge trap (toggle)",
            Self::OutOfShield => "Out of shield",
            Self::AutoGrab => "Auto grab (shield)",
            Self::AutoReflect => "Auto-reflect",
            Self::AutoShield => "Auto-shield",
            Self::AutoWalk => "Auto Walk",
            Self::TiltTurnDown => "Face down tilt",
            Self::TiltTurnForward => "Face forward tilt",
            Self::TiltTurnUp => "Face up tilt",
            Self::CounterAim => "Aim confirmed counter",
            Self::AutoDi => "Auto DI (experimental)",
            Self::AutoSdi => "Auto SDI (experimental)",
            Self::ButtonsPage => "Button recipes",
            Self::ModesPage => "Assist modes",
            Self::LedgePage => "Ledge traps",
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
    pub appearance_row: usize,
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
    binding_roles_stamp: Option<(ControlLayout, [usize; PresetSlot::COUNT], u64, bool)>,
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
    pub row: MenuRow,
    /// Stable indices into five ledge lists and two manual-button lists.
    pub choices: [usize; PresetSlot::COUNT],
    pub roll_rules: bool,
    pub held_ledge_disabled: bool,
    pub spacing_disabled: bool,
    pub counter_disabled: bool,
    pub auto_parry: bool,
    pub shield_backup: bool,
    pub auto_grab_disabled: bool,
    pub fastest_punish: bool,
    pub combo_assist: bool,
    pub manual_assist: bool,
    rule_binding_stamp: Option<u64>,
    pub y_fighter_kind: i32,
    pub revision: u64,
    /// Displayed values/page changed; cursor-only navigation leaves this stable.
    pub content_revision: u64,
    pub recipe_revision: u64,
    mode_editor_origin: Option<(MenuRow, [usize; PresetSlot::COUNT])>,
    mode_rule_list: bool,
    mode_rule_cursor: usize,
    auto_add_event: usize,
    /// Runtime shield-grab recipe configuration state used by tuning visibility.
    auto_grab_configured: u8,
    pub has_reactions: bool,
    pub recipe_editing: bool,
    pub preview_slot: Option<PresetSlot>,
    // Suppress a bound physical button until release, even after its tape ends.
    button_latch: u32,
    held_binding: Option<PresetSlot>,
    pub save_requested: bool,
    pub delete_requested: bool,
    pub default_requested: bool,
    menu_editing_allowed: bool,
    match_visibility_pending: bool,
    catalog: Option<Box<catalog::Catalog>>,
    pub save_status: Option<String>,
    editor: Option<Box<editor::RecipeEditor>>,
    hold: HoldRepeat,
    /// Minus hides/shows the panel and never starts a gameplay tool.
    pub menu_hidden: bool,
    /// First Minus page: saved recipe selection and Training L3 test, without editing.
    pub quick_menu: bool,
    /// Third page groups existing non-sequence modes and toggles.
    pub modes_menu: bool,
    /// Selected Training category: ledge, buttons, reactions, assists, or fighter.
    pub training_category: u8,
    pub battle_log_section: usize,
    pub battle_log_scroll: u8,
    /// Category layout is explicitly active; legacy menu routes remain distinct.
    pub training_categories_active: bool,
    pub button_menu: bool,
    pub auto_ledge: bool,
    pub tuning: crate::fighters::fighter_tuning::Tuning,
    pub tuning_values: crate::fighters::fighter_tuning::Values,
    pub tuning_page: bool,
    /// Selected group of fighter settings; independent of the main category tabs.
    pub tuning_row: usize,
    pub tuning_save_requested: bool,
    pub saved_tuning: crate::fighters::fighter_tuning::Tuning,
    /// Retained snapshot compatibility; category selection is no longer a page.
    pub training_tab_focus: bool,
    pub menu_action_cursor: Option<usize>,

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
            shield_backup: true,
            fastest_punish: true,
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
            MenuRow::AutoParry => &mut self.auto_parry,
            MenuRow::ShieldBackup => &mut self.shield_backup,
            MenuRow::AutoGrab => &mut self.auto_grab_disabled,
            MenuRow::FastestPunish => &mut self.fastest_punish,
            MenuRow::ComboAssist => &mut self.combo_assist,
            MenuRow::ManualAssist => &mut self.manual_assist,
            MenuRow::AutoTech => &mut self.auto_tech,
            MenuRow::AutoReflect if !self.reflect_unavailable => &mut self.auto_reflect,
            MenuRow::AutoShield => &mut self.auto_shield,
            MenuRow::AutoLedge => &mut self.auto_ledge,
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
            MenuRow::TiltTurnDown => TILT_TURN_DOWN,
            MenuRow::TiltTurnForward => TILT_TURN_FORWARD,
            MenuRow::TiltTurnUp => TILT_TURN_UP,
            MenuRow::CounterAim => COUNTER_AIM_AFTER_ACTIVATION,
            _ => return None,
        })
    }
    pub fn tuning_toggle(&self, row: MenuRow) -> Option<bool> {
        Self::tuning_toggle_index(row)
            .map(|i| self.tuning.0[i].unwrap_or(self.tuning_values[i]) == 1.0)
    }
    /// Applies the selected adjustment mode to the value.
    fn adjust_mode(&mut self, _forward: bool) {
        match self.row {
            row if Self::tuning_toggle_index(row).is_some() => {
                let i = Self::tuning_toggle_index(row).unwrap();
                let enabled = self.tuning.0[i].unwrap_or(self.tuning_values[i]) == 1.0;
                self.tuning.0[i] = Some(f32::from(!enabled));
                self.recipes_edited("Unsaved fighter settings — Fighter settings / Y: Save");
            }
            MenuRow::AutoMash => self.toggle_mash = true,
            row => {
                if let Some(flag) = self.mode_flag(row) {
                    *flag = !*flag;
                    match row {
                        MenuRow::HeldLedge | MenuRow::AutoSpacing => self.binding_roles_stamp = None,
                        MenuRow::AutoCounter => {
                            self.counter_toggled = false;
                            self.binding_roles_stamp = None;
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    /// Ledge autopilot stays OFF unless separately enabled by the user.
    pub fn sequence_enabled(&self, base: bool) -> bool {
        base || self.preview_slot.is_some() || self.ledge_mode()
    }
    /// Returns the current settings view.
    pub fn settings(&self, presets: &MenuPresets, base: AssistSettings) -> AssistSettings {
        // Cache selected file timelines. There is no fighter-function fallback.
        let mut s = self.tuning.apply(base);
        s.enabled = self.sequence_enabled(base.enabled);
        s.sequence_overrides = [None; PresetSlot::COUNT];
        s.response_choices = [None; PresetSlot::COUNT];
        for slot in PresetSlot::ALL {
            let index = self.choices[slot as usize];
            let Some(source) = self.source(presets, slot, index) else {
                continue;
            };
            let mut sequence = self
                .editor
                .as_ref()
                .and_then(|e| e.compiled((slot as usize, index)))
                .unwrap_or_else(|| source.sequence());
            if sequence.reaction.active() && self.preview_slot != Some(slot) {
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
    /// Checks whether the tuning section is visible.
    fn tuning_visible(&self, i: usize) -> bool {
        if i >= crate::fighters::fighter_tuning::COUNT {
            return false;
        }
        crate::fighters::fighter_tuning::Tuning::visible(self.y_fighter_kind, i)
            && !crate::fighters::fighter_tuning::Tuning::is_bool(i)
    }
    /// The first visible fighter-setting row at or after `row`, wrapping to the first one.
    fn tuning_visible_index(&self, row: usize) -> usize {
        (row..crate::fighters::fighter_tuning::COUNT)
            .find(|i| self.tuning_visible(*i))
            .or_else(|| {
                (0..crate::fighters::fighter_tuning::COUNT).find(|i| self.tuning_visible(*i))
            })
            .unwrap_or(0)
    }
    /// Returns the current recipe-input validation error, if any.
    fn recipe_input_error(&self, presets: &MenuPresets) -> Option<String> {
        let slot = self.row.slot()?;
        let key = (slot as usize, self.choices[slot as usize]);
        let sequence = if let Some(editor) = self.editor.as_ref().filter(|e| e.has(key)) {
            match editor.compiled(key) {
                Some(s) => s,
                None => return Some("Too many expanded steps; remove a step or delay".into()),
            }
        } else {
            self.source(presets, slot, key.1)?.sequence()
        };
        if sequence.builtin.is_some() || sequence.mode.is_some() {
            return None;
        }
        if sequence.len == 0 {
            return Some("Add an action before testing or saving".into());
        }
        crate::policies::reaction_rules::validate_response(sequence).err()
    }
    /// Checks whether the recipe differs from its saved value.
    pub fn recipe_modified(&self, slot: PresetSlot) -> bool {
        let index = self.choices[slot as usize];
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
    /// A toggled ledge watch stays reserved even while manual input temporarily
    /// pauses its movement. Safety tech/mash and ledge shield are separate.
    pub fn reserves_automatic_modes(&self) -> bool {
        self.defensive_owner().is_some()
            || self.ledge_mode()
            || self.preview_slot.is_some()
            || !self.auto_spacing_held()
                && self.native_buttons(self.binding_layout.policy_buttons(self.binding_physical))
                    & MAPPER_L
                    != 0
    }
    /// Checks whether autopilot assistance is currently held.
    pub fn autopilot_held(&self, buttons: u32) -> bool {
        self.ledge_mode()
            && !self.cancel_pending
            && (buttons & MAPPER_DPAD_BUTTONS == 0 || self.menu_navigation())
    }
    /// Cursor/page moved; displayed values did not.
    fn view_changed(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }
    /// Displayed values or the page changed.
    fn content_changed(&mut self) {
        self.content_revision = self.content_revision.wrapping_add(1);
        self.view_changed();
    }
    /// A menu change cancels any running test or held binding.
    fn changed(&mut self) {
        self.content_changed();
        self.held_binding = None;
        self.preview_slot = None;
        self.cancel_pending = true;
        // Binding changes require a Y release before the new mode can run.
    }
    /// Recipe data changed: caches keyed on `recipe_revision` must rebuild.
    fn bump_recipes(&mut self) {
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
        self.pad_quarantine = self
            .binding_layout
            .binding_ownership(MAPPER_DPAD_BUTTONS | MAPPER_X);
        self.cancel_actions();
    }
    /// Observe real releases while another tool owns input. Do not navigate,
    /// toggle mash, consume buttons or run an assist during passthrough.
    /// Remember held directions too, so resuming cannot synthesize a menu tap.
    pub fn observe_passthrough(&mut self, buttons: u32) {
        self.observe_physical_passthrough(
            self.binding_layout.physical_buttons(buttons),
            self.binding_layout,
        );
    }
    /// Observes the physical passthrough.
    pub fn observe_physical_passthrough(&mut self, physical: u32, layout: ControlLayout) {
        let buttons = layout.policy_buttons(physical);
        self.binding_layout = layout;
        self.binding_physical = physical;
        self.binding_previous = Some(physical);
        self.binding_ready |= !physical & bindings::BUTTON_MASK;
        self.button_latch &= layout.binding_ownership(physical);
        self.held_binding = None;
        self.preview_slot = None;
        self.hold.reset();
        self.previous = Some(buttons);
        self.pad_quarantine &= layout.binding_ownership(physical);
        self.passthrough_directions = buttons & MAPPER_DPAD_BUTTONS;
        self.trigger_ready |= !buttons & (MAPPER_L | bindings::BUTTON_MASK);
    }
    /// Keep real edge history while a visible editor waits for its save worker.
    /// Do not accumulate invisible edits or replay a held Save on completion.
    /// A Training worker must not keep its editor/layout alive in another mode
    /// or skip first-frame scene defaults at the next battle entry.
    pub fn waits_for_training_save(&self, training: bool, busy: bool) -> bool {
        training && busy && !self.match_visibility_pending && !self.menu_hidden
    }
    /// Waits for the pending save operation to complete.
    pub fn wait_for_save(&mut self, buttons: u32) -> u32 {
        self.observe_passthrough(buttons);
        self.cancel_pending = false;
        self.toggle_mash = false;
        self.clear_requests();
        self.button_latch &= buttons;
        buttons & !MAPPER_PLUS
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
        self.training_tab_focus = false;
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
        if self.mode_editor_origin.is_some() {
            self.training_category = u8::MAX;
            self.training_categories_active = false;
        }
        self.training_tab_focus = false;
        if self.mode_editor_origin.is_some() && !self.mode_rule_list {
            self.recipe_editing = false;
            self.mode_rule_list = true;
            self.close_tools();
            self.content_changed();
            return;
        }
        if let Some(row) = self.restore_mode_choices() {
            self.close_tools();
            self.row = row;
            self.menu_hidden = false;
            self.modes_menu = true;
            self.quick_menu = false;
            self.recipe_editing = false;
            self.tuning_page = false;
            self.content_changed();
            return;
        }
        self.tuning_page = false;
        self.close_tools();
        self.button_menu = self.row.slot().is_some_and(|s| s.is_button());
        self.menu_hidden = false;
        self.quick_menu = true;
        self.modes_menu = false;
        self.training_tab_focus = false;
        self.recipe_editing = false;
        if !Self::QUICK_ROWS.contains(&self.row) {
            self.row = MenuRow::Neutral;
        }
        self.content_changed();
    }
    /// Resolve the new battle's visibility on its first scene-aware input.
    /// Every battle starts with the menu hidden; Minus opens it.
    pub fn begin_match(&mut self) {
        self.training_category = u8::MAX;
        self.training_categories_active = false;
        self.training_tab_focus = false;
        self.menu_hidden = true;
        self.match_visibility_pending = true;
        self.button_menu = false;
        self.quick_menu = false;
        self.modes_menu = false;
        self.row = MenuRow::Neutral;
        self.content_changed();
        self.reset_inputs();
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
