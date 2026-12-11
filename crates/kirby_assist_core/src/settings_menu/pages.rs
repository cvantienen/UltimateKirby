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
    pub const BUTTON_ROWS: [MenuRow; 10] = [
        MenuRow::XSequence,
        MenuRow::YSequence,
        MenuRow::DpadUp,
        MenuRow::DpadDown,
        MenuRow::DpadLeft,
        MenuRow::DpadRight,
        MenuRow::L3Sequence,
        MenuRow::R3Sequence,
        MenuRow::LedgePage,
        MenuRow::ModesPage,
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
    /// Rows shown in Training's reaction category.
    pub const REACTION_ROWS: [MenuRow; 6] = [
        MenuRow::RollRules,
        MenuRow::ShieldPressure,
        MenuRow::SpotPunish,
        MenuRow::OutOfShield,
        MenuRow::GrabDodge,
        MenuRow::AutoCounter,
    ];
    /// Rows shown in Training's assist-toggle and advanced category.
    pub const TOGGLE_ROWS: [MenuRow; 10] = [
        MenuRow::AutoShield,
        MenuRow::AutoReflect,
        MenuRow::AutoLedge,
        MenuRow::AutoTech,
        MenuRow::AutoDi,
        MenuRow::AutoSdi,
        MenuRow::AutoMash,
        MenuRow::TiltTurn,
        MenuRow::IdleCrouch,
        MenuRow::RollRead,
    ];
    pub const REACTION_ASSIST_ROWS: [MenuRow; 16] = [
        MenuRow::RollRules,
        MenuRow::ShieldPressure,
        MenuRow::SpotPunish,
        MenuRow::OutOfShield,
        MenuRow::GrabDodge,
        MenuRow::AutoCounter,
        MenuRow::AutoShield,
        MenuRow::AutoReflect,
        MenuRow::AutoLedge,
        MenuRow::AutoTech,
        MenuRow::AutoDi,
        MenuRow::AutoSdi,
        MenuRow::AutoMash,
        MenuRow::TiltTurn,
        MenuRow::IdleCrouch,
        MenuRow::RollRead,
    ];
    /// Category names shown by the Training menu's tab strip.
    pub const TRAINING_CATEGORIES: [&'static str; 6] = [
        "Ledge",
        "Buttons",
        "Reactions & Assists",
        "Fighter settings",
        "Appearance",
        "Battle logs",
    ];
    pub const BATTLE_LOG_CATEGORY: u8 = 5;

    pub fn battle_logs_page(&self) -> bool {
        self.training_categories_active && self.training_category == Self::BATTLE_LOG_CATEGORY
    }

    pub fn page_title(&self) -> String {
        if self.tuning_page {
            format!(
                "Fighter / {}",
                Self::TUNING_GROUPS[self.tuning_group.min(Self::TUNING_GROUPS.len() - 1)]
            )
        } else {
            Self::TRAINING_CATEGORIES
                .get(self.training_category as usize)
                .unwrap_or(&"Kirby Assist")
                .to_string()
        }
    }

    pub(super) fn next_menu_page(&mut self) {
        if self.tuning_page {
            let next = ((self.tuning_group + 1)..Self::TUNING_GROUPS.len()).find(|group| {
                (0..crate::fighters::fighter_tuning::COUNT)
                    .any(|i| self.tuning_visible(i) && Self::tuning_row_group(i) == *group)
            });
            if let Some(group) = next {
                self.tuning_group = group;
                self.tuning_row = self.tuning_visible_index(0);
                self.close_tools();
                self.menu_action_cursor = None;
                self.hold.reset();
                self.content_changed();
                return;
            }
        }
        self.set_training_category(
            (self.training_category + 1) % Self::TRAINING_CATEGORIES.len() as u8,
        );
    }
    /// Numeric settings available on the final Training category.
    pub const FIGHTER_ROWS: [MenuRow; 1] = [MenuRow::FighterSettings];
    /// `ASSIST_ROWS` is a configuration value used by the Smash runtime.
    pub const ASSIST_ROWS: [MenuRow; 20] = [
        MenuRow::AutoShield,
        MenuRow::RollRules,
        MenuRow::ShieldPressure,
        MenuRow::SpotPunish,
        MenuRow::OutOfShield,
        MenuRow::GrabDodge,
        MenuRow::AutoReflect,
        MenuRow::AutoCounter,
        MenuRow::AutoLedge,
        MenuRow::AutoTech,
        MenuRow::AutoDi,
        MenuRow::AutoSdi,
        MenuRow::AutoMash,
        MenuRow::TiltTurn,
        MenuRow::IdleCrouch,
        MenuRow::RollRead,
        MenuRow::LedgePage,
        MenuRow::ButtonsPage,
        MenuRow::FighterSettings,
        MenuRow::ModesPage,
    ];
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
    /// Builds the rows visible in the current settings page.
    pub fn display_rows(&self) -> &'static [MenuRow] {
        if self.appearance_page() || self.battle_logs_page() {
            &[]
        } else if self.training_categories_active && self.training_category == 3 && self.tuning_page
        {
            &Self::FIGHTER_ROWS
        } else if !self.training_categories_active || self.training_category == u8::MAX {
            if self.modes_menu {
                &Self::ASSIST_ROWS
            } else {
                &MenuRow::ALL
            }
        } else if self.tuning_page {
            &Self::FIGHTER_ROWS
        } else if self.managing() || self.recipe_editing {
            &MenuRow::ALL
        } else {
            match self.training_category {
                1 => &Self::TRAINING_BUTTON_ROWS,
                2 => &Self::REACTION_ASSIST_ROWS,
                _ => &Self::TRAINING_LEDGE_ROWS,
            }
        }
    }
    pub fn editing_allowed(&self) -> bool {
        self.menu_editing_allowed
    }

    /// Selects one of Training's navigation categories.
    pub fn set_training_category(&mut self, category: u8) {
        if self.restore_mode_choices().is_some() {
            self.binding_roles_stamp = None;
        }
        self.close_tools();
        self.menu_action_cursor = None;
        self.training_categories_active = true;
        self.training_category = category % Self::TRAINING_CATEGORIES.len() as u8;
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
            self.tuning_group = (0..Self::TUNING_GROUPS.len())
                .find(|group| {
                    (0..crate::fighters::fighter_tuning::COUNT)
                        .any(|i| self.tuning_visible(i) && Self::tuning_row_group(i) == *group)
                })
                .unwrap_or(0);
            self.tuning_row = self.tuning_visible_index(0);
        } else if let Some(row) = self
            .display_rows()
            .iter()
            .copied()
            .find(|row| self.row_visible(*row))
        {
            self.row = row;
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
        self.recipe_editing = self.tuning_page;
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
        if self.tuning_page || self.training_tab_focus {
            return false;
        }
        if self.training_categories_active && !self.managing() && !self.recipe_editing {
            return self.display_rows().contains(&row) && self.row_available(row);
        }
        if Self::page_link(row) {
            return self.page_link_visible(row);
        }
        self.row_on_page(row) && self.row_available(row)
    }
    /// Checks whether the page link is visible in the current viewport.
    pub(super) fn page_link_visible(&self, row: MenuRow) -> bool {
        match row {
            MenuRow::FighterSettings => true,
            MenuRow::LedgePage => self.button_menu || self.modes_menu,
            MenuRow::ButtonsPage => !self.button_menu,
            MenuRow::ModesPage => !self.modes_menu,
            _ => false,
        }
    }
    /// Checks whether a row belongs to the requested page.
    pub(super) fn row_on_page(&self, row: MenuRow) -> bool {
        let slot = row.slot();
        if self.modes_menu {
            slot.is_none()
        } else {
            slot.is_some_and(|s| s.is_button() == self.button_menu)
        }
    }
    /// Rows hidden by the build, the fighter or the reaction mode.
    pub(super) fn row_available(&self, row: MenuRow) -> bool {
        match row {
            MenuRow::RollRead | MenuRow::AutoCounter => false,
            MenuRow::ShieldPressure | MenuRow::SpotPunish => !self.simplified_reactions,
            MenuRow::IdleCrouch => self.y_fighter_kind == crate::fighters::fighter_kinds::KIRBY,
            MenuRow::TiltTurn => {
                crate::config::button_bindings::Mode::TiltTurn.supports(self.y_fighter_kind)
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
