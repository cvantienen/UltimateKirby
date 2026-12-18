//! Menu page categories, row visibility, and navigation.
use super::*;

impl MenuSelection {
    /// `QUICK_ROWS` is a configuration value used by the Smash runtime.
    pub const QUICK_ROWS: [MenuRow; PresetSlot::COUNT] = [
        MenuRow::Neutral,
        MenuRow::Jump,
        MenuRow::Roll,
        MenuRow::Attack,
        MenuRow::Drop,
        MenuRow::XSequence,
        MenuRow::YSequence,
        MenuRow::DpadUp,
        MenuRow::DpadDown,
        MenuRow::DpadLeft,
        MenuRow::DpadRight,
        MenuRow::L3Sequence,
        MenuRow::R3Sequence,
    ];
    /// Rows shown in Training's ledge category.
    pub const TRAINING_LEDGE_ROWS: [MenuRow; 5] = [
        MenuRow::Neutral,
        MenuRow::Jump,
        MenuRow::Roll,
        MenuRow::Attack,
        MenuRow::Drop,
    ];
    /// Rows shown in Training's button category.
    pub const TRAINING_BUTTON_ROWS: [MenuRow; 8] = [
        MenuRow::XSequence,
        MenuRow::YSequence,
        MenuRow::DpadUp,
        MenuRow::DpadDown,
        MenuRow::DpadLeft,
        MenuRow::DpadRight,
        MenuRow::L3Sequence,
        MenuRow::R3Sequence,
    ];
    pub const ASSIST_ROWS: [MenuRow; 18] = [
        MenuRow::RollRules,
        MenuRow::OutOfShield,
        MenuRow::GrabDodge,
        MenuRow::AutoShield,
        MenuRow::AutoCounter,
        MenuRow::AutoReflect,
        MenuRow::HeldLedge,
        MenuRow::AutoSpacing,
        MenuRow::AutoTech,
        MenuRow::AutoDi,
        MenuRow::AutoSdi,
        MenuRow::AutoMash,
        MenuRow::ComboAssist,
        MenuRow::ManualAssist,
        MenuRow::TiltTurn,
        MenuRow::IdleCrouch,
        MenuRow::AutoWalk,
        MenuRow::CounterAim,
    ];
    pub const TRAINING_CATEGORIES: [&'static str; 6] = [
        "Ledge",
        "Buttons",
        "Assistance",
        "Fighter settings",
        "Appearance",
        "Battle logs",
    ];
    // Page IDs are also used by saved menu state. Navigation has its own order.
    pub const PAGE_ORDER: [u8; 6] = [0, 1, 2, 3, 4, 5];

    pub fn page_position(category: u8) -> usize {
        Self::PAGE_ORDER.iter().position(|&page| page == category).unwrap_or(0)
    }

    #[cfg(test)]
    pub(super) fn adjacent_page(category: u8, forward: bool) -> u8 {
        Self::PAGE_ORDER[cycle(Self::page_position(category), Self::PAGE_ORDER.len(), forward)]
    }

    pub const BATTLE_LOG_CATEGORY: u8 = 5;
    pub const BATTLE_LOG_SCROLL_STEPS: u8 = 8;
    pub const BATTLE_LOG_SECTIONS: [&'static str; 5] = ["Overview", "Capture quality", "Recording losses", "Match and buffer", "Assist decisions"];

    pub fn battle_logs_page(&self) -> bool {
        self.training_categories_active && self.training_category == Self::BATTLE_LOG_CATEGORY
    }

    pub fn page_title(&self) -> String {
        if self.tuning_page {
            "Fighter settings".to_owned()
        } else {
            Self::TRAINING_CATEGORIES
                .get(self.training_category as usize)
                .unwrap_or(&"Kirby Assist")
                .to_string()
        }
    }

    pub fn current_page(&self) -> u8 {
        if self.training_category < Self::TRAINING_CATEGORIES.len() as u8 {
            self.training_category
        } else if self.tuning_page {
            3
        } else if self.modes_menu {
            2
        } else if self.button_menu {
            1
        } else {
            0
        }
    }

    pub const FIGHTER_ROWS: [MenuRow; 1] = [MenuRow::FighterSettings];
    pub const TUNING_SECTIONS: [&'static str; 8] = [
        "Grab and dodge", "Shield", "Tech", "Reflect", "Counter", "Tilts", "Spacing", "Movement",
    ];

    pub fn tuning_section_index(setting: usize) -> usize {
        use crate::fighters::fighter_tuning::*;
        match setting {
            GRAB_RANGE | GRAB_DODGE_LOOKAHEAD | GRAB_DODGE_PADDING | GRAB_DODGE_HEIGHT
            | AUTO_GRAB_CLOSE => 0,
            SHIELD_WARNING_X..=SHIELD_HOLD | SHIELD_SCAN_Y => 1,
            TECH_HALF_WIDTH..=TECH_CEILING_PADDING => 2,
            REFLECT_DEFAULT..=REFLECT_HALF_DEPTH => 3,
            COUNTER_STARTUP..=COUNTER_HALF_DEPTH | COUNTER_AIM_AFTER_ACTIVATION => 4,
            TILT_TURN_DOWN..=TILT_TURN_UP => 5,
            AUTO_SPACING_ENGAGEMENT_RANGE | AUTO_SPACING_ENGAGEMENT_HEIGHT
            | AUTO_SPACING_POKE | AUTO_SPACING_AERIAL => 6,
            _ => 7,
        }
    }

    pub fn tuning_section_available(&self, section: usize) -> bool {
        section < Self::TUNING_SECTIONS.len() &&
            (0..crate::fighters::fighter_tuning::COUNT)
                .any(|i| Self::tuning_section_index(i) == section && self.tuning_visible(i))
    }

    pub fn tuning_section_expanded(&self, section: usize) -> bool {
        section < Self::TUNING_SECTIONS.len() && self.tuning_expanded & (1 << section) != 0
    }

    /// Stable setting IDs and section header IDs in controller navigation order.
    pub fn tuning_rows(&self) -> impl Iterator<Item = usize> + '_ {
        let count = crate::fighters::fighter_tuning::COUNT;
        (0..Self::TUNING_SECTIONS.len())
            .filter(|&section| self.tuning_section_available(section))
            .flat_map(move |section| {
                std::iter::once(count + section).chain((0..count).filter(move |&i| {
                    self.tuning_section_expanded(section)
                        && Self::tuning_section_index(i) == section && self.tuning_visible(i)
                }))
            })
    }

    pub fn selected_tuning_section(&self) -> Option<usize> {
        let count = crate::fighters::fighter_tuning::COUNT;
        let section = if self.tuning_row < count {
            Self::tuning_section_index(self.tuning_row)
        } else {
            self.tuning_row - count
        };
        self.tuning_section_available(section).then_some(section)
    }

    pub(super) fn toggle_tuning_section(&mut self) {
        if let Some(section) = self.selected_tuning_section() {
            self.tuning_expanded ^= 1 << section;
            self.tuning_row = crate::fighters::fighter_tuning::COUNT + section;
            self.hold.reset();
            self.content_changed();
        }
    }
    /// Physical L is the sole menu-navigation modifier.
    pub(super) fn menu_navigation(&self) -> bool {
        !self.menu_hidden && self.binding_physical & MAPPER_L != 0
    }
    /// Moves the selection among rows in the current page.
    pub(super) fn navigate_row(&mut self, forward: bool) {
        let rows = self.display_rows();
        let mut index = rows.iter().position(|r| *r == self.row).unwrap_or(0);
        for _ in 0..rows.len() {
            index = cycle(index, rows.len(), forward);
            if self.row_visible(rows[index]) {
                self.row = rows[index];
                break;
            }
        }
    }
    /// Returns the current page's row order before visibility filtering.
    pub fn display_rows(&self) -> &'static [MenuRow] {
        if self.appearance_page() || self.battle_logs_page() {
            &[]
        } else if self.tuning_page {
            &Self::FIGHTER_ROWS
        } else if self.modes_menu {
            &Self::ASSIST_ROWS
        } else if self.button_menu {
            &Self::TRAINING_BUTTON_ROWS
        } else {
            &Self::TRAINING_LEDGE_ROWS
        }
    }

    pub fn editing_allowed(&self) -> bool {
        self.menu_editing_allowed
    }
    pub fn preview_allowed(&self) -> bool {
        self.editing_allowed() && self.uses_recipe_drafts()
    }
    pub fn uses_recipe_drafts(&self) -> bool {
        !self.menu_preview_disabled
    }

    /// Opening an assignment page skips the empty editor template.
    pub(super) fn open_category(&mut self, category: u8) {
        self.menu_hidden = false;
        self.set_training_category(category);
        self.quick_menu = self.training_category < 2;
    }

    /// Selects one of Training's navigation categories.
    pub fn set_training_category(&mut self, category: u8) {
        let current = self.current_page() as usize;
        if current < self.page_rows.len() && !self.recipe_editing && !self.managing() && !self.assist_rule_page() {
            self.page_rows[current] = Some(self.row);
            if self.tuning_page { self.page_tuning_row = self.tuning_row; }
        }
        self.navigation_blocked |= self.binding_physical & MAPPER_DPAD_BUTTONS;
        if self.restore_mode_choices().is_some() {
            self.binding_roles_stamp = None;
        }
        self.close_tools();
        self.select_pending = false;
        self.dropdown = None;
        self.popup_scroll = 0;
        self.menu_action_cursor = None;
        self.training_categories_active = true;
        self.training_category = category % Self::TRAINING_CATEGORIES.len() as u8;
        self.battle_log_section = 0;
        self.battle_log_scroll = 0;
        self.button_menu = self.training_category == 1;
        self.modes_menu = self.training_category == 2;
        self.quick_menu = false;
        self.recipe_editing = false;
        self.mode_rule_list = false;
        self.mode_rule_cursor = 0;
        self.tuning_page = self.training_category == 3;
        self.hold.reset();
        self.row = match self.training_category {
            1 => MenuRow::XSequence,
            2 => MenuRow::RollRules,
            3 => MenuRow::FighterSettings,
            _ => MenuRow::Neutral,
        };
        if self.tuning_page {
            self.tuning_row = self.tuning_visible_index(self.page_tuning_row);
        } else if let Some(row) = self
            .display_rows()
            .iter()
            .copied()
            .find(|row| self.row_visible(*row))
        {
            self.row = row;
        }
        if let Some(row) = self.page_rows[self.training_category as usize] {
            if self.row_visible(row) { self.row = row; }
        }
        self.content_changed();
    }
    /// Checks whether the row is visible in the current viewport.
    pub fn row_visible(&self, row: MenuRow) -> bool {
        !self.tuning_page
            && self.display_rows().contains(&row)
            && self.row_available(row)
    }
    /// Rows hidden by the build, the fighter or the reaction mode.
    pub(super) fn row_available(&self, row: MenuRow) -> bool {
        if let Some(index) = Self::tuning_toggle_index(row) {
            return crate::fighters::fighter_tuning::Tuning::visible(self.y_fighter_kind, index);
        }
        match row {
            MenuRow::AutoCounter => crate::fighters::auto_counter::supports(self.y_fighter_kind),
            MenuRow::IdleCrouch => crate::config::button_bindings::Mode::IdleCrouch.supports(self.y_fighter_kind),
            MenuRow::ComboAssist => {
                use crate::shared::controller::fighter_capabilities::{supports, Capability};
                supports(self.y_fighter_kind, Capability::FairFollowup)
                    || supports(self.y_fighter_kind, Capability::TripFollowup)
            }
            MenuRow::AutoReflect => crate::fighters::game_and_watch::Config::for_fighter(
                self.y_fighter_kind,
                self.tuning,
            )
            .is_some(),
            _ => true,
        }
    }
}
