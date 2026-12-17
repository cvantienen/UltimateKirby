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
    /// `LEDGE_ROWS` is a configuration value used by the Smash runtime.
    pub const LEDGE_ROWS: [MenuRow; 8] = [
        MenuRow::Neutral,
        MenuRow::Jump,
        MenuRow::Roll,
        MenuRow::Attack,
        MenuRow::Drop,
        MenuRow::ButtonsPage,
        MenuRow::ModesPage,
        MenuRow::FighterSettings,
    ];
    /// `BUTTON_ROWS` is a configuration value used by the Smash runtime.
    pub const BUTTON_ROWS: [MenuRow; 11] = [
        MenuRow::XSequence,
        MenuRow::YSequence,
        MenuRow::DpadUp,
        MenuRow::DpadDown,
        MenuRow::DpadLeft,
        MenuRow::DpadRight,
        MenuRow::ModesPage,
        MenuRow::LedgePage,
        MenuRow::FighterSettings,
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
    /// Assistance order shared by Training and the legacy menu.
    pub const ASSIST_ROWS: [MenuRow; 23] = [
        MenuRow::RollRules,
        MenuRow::OutOfShield,
        MenuRow::AutoGrab,
        MenuRow::ShieldBackup,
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
        // Training already has direct category navigation.
        MenuRow::LedgePage,
        MenuRow::ButtonsPage,
        MenuRow::FighterSettings,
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
    pub const BATTLE_LOG_SECTIONS: [&'static str; 4] = ["Overview", "Capture quality", "Recording losses", "Match and buffer"];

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

    /// Numeric settings available on the final Training category.
    pub const FIGHTER_ROWS: [MenuRow; 1] = [MenuRow::FighterSettings];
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
        } else if self.browsing_training_page() {
            match self.training_category {
                1 => &Self::TRAINING_BUTTON_ROWS,
                2 => &Self::ASSIST_ROWS,
                _ => &Self::TRAINING_LEDGE_ROWS,
            }
        } else if self.modes_menu {
            &Self::ASSIST_ROWS
        } else if self.button_menu {
            &Self::BUTTON_ROWS
        } else {
            &Self::LEDGE_ROWS
        }
    }

    fn browsing_training_page(&self) -> bool {
        self.training_categories_active
            && self.training_category != u8::MAX
            && !self.managing()
            && !self.recipe_editing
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
        self.page_hold = None;
        self.menu_action_cursor = None;
        self.command_group = None;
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
        self.training_tab_focus = false;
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
    /// Builds the navigation link for a settings page.
    pub fn page_link(row: MenuRow) -> bool {
        matches!(
            row,
            MenuRow::LedgePage
                | MenuRow::ButtonsPage
                | MenuRow::ModesPage
                | MenuRow::FighterSettings
        )
    }
    /// Opens the requested settings page.
    pub(super) fn open_page(&mut self, row: MenuRow) {
        self.hold.reset();
        self.menu_hidden = false;
        self.tuning_page = row == MenuRow::FighterSettings;
        self.recipe_editing = false;
        self.modes_menu = row == MenuRow::ModesPage;
        self.button_menu = row == MenuRow::ButtonsPage;
        self.training_category = u8::MAX;
        self.training_categories_active = false;
        self.training_tab_focus = false;
        self.quick_menu = !self.modes_menu;
        self.row = match row {
            MenuRow::ButtonsPage => MenuRow::XSequence,
            MenuRow::ModesPage => MenuRow::RollRules,
            MenuRow::FighterSettings => MenuRow::FighterSettings,
            _ => MenuRow::Neutral,
        };
        self.close_catalog();
        self.content_changed();
    }
    /// Checks whether the row is visible in the current viewport.
    pub fn row_visible(&self, row: MenuRow) -> bool {
        !self.tuning_page
            && !self.training_tab_focus
            && self.display_rows().contains(&row)
            && !(Self::page_link(row) && self.browsing_training_page())
            && self.row_available(row)
    }
    /// Rows hidden by the build, the fighter or the reaction mode.
    pub(super) fn row_available(&self, row: MenuRow) -> bool {
        if let Some(index) = Self::tuning_toggle_index(row) {
            return crate::fighters::fighter_tuning::Tuning::visible(self.y_fighter_kind, index);
        }
        match row {
            MenuRow::AutoCounter => crate::fighters::auto_counter::supports(self.y_fighter_kind),
            MenuRow::IdleCrouch | MenuRow::ComboAssist => self.y_fighter_kind == crate::fighters::fighter_kinds::KIRBY,
            MenuRow::AutoReflect => crate::fighters::game_and_watch::Config::for_fighter(
                self.y_fighter_kind,
                self.tuning,
            )
            .is_some(),
            _ => true,
        }
    }
}
