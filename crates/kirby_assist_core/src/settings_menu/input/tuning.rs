use super::*;

impl MenuSelection {
    /// Returns an optional `tuning_input` value.
    pub(super) fn tuning_input(&mut self, s: &Sample) -> Option<u32> {
        if !(s.editing && s.navigation && self.tuning_page) {
            return None;
        }
        if !s.allow_editing {
            return Some(s.consume(MAPPER_L | EDITOR_OWNED_BUTTONS));
        }
        if !(0..crate::fighters::fighter_tuning::COUNT).any(|i| self.tuning_group_visible(i)) {
            self.change_tuning_group(true);
        }
        self.tuning_row = self.tuning_visible_index(self.tuning_row);
        let repeat = self
            .hold
            .step(if s.pad.count_ones() == 1 { s.pad } else { 0 });
        if s.pressed & MAPPER_B != 0 {
            self.pad_quarantine |= s.buttons & EDITOR_OWNED_BUTTONS;
            self.open_page(MenuRow::LedgePage);
        } else if !s.toggled && (s.pad_pressed() || repeat) {
            if s.pad & (DPAD_UP | DPAD_DOWN) != 0 {
                let steps = Self::navigation_steps(s.buttons);
                let initial_row = self.tuning_row;
                for _ in 0..steps {
                    let next = self.next_tuning_row(s.pad == DPAD_DOWN);
                    if next == initial_row {
                        break;
                    }
                    self.tuning_row = next;
                }
            } else if self.tuning_row < crate::fighters::fighter_tuning::COUNT
                && !crate::fighters::fighter_tuning::Tuning::is_bool(self.tuning_row)
            {
                self.adjust_tuning(s.pad == DPAD_RIGHT);
            }
            if s.pad & (DPAD_UP | DPAD_DOWN) != 0 {
                self.view_changed();
            } else {
                self.changed();
            }
        } else if s.pressed & MAPPER_X != 0 {
            self.tuning.0[self.tuning_row] = None;
            self.recipes_edited("Default restored — hold L + Y to save");
            self.changed();
        } else if s.pressed & MAPPER_Y != 0 {
            self.tuning_save_requested = self.command_buttons(s.buttons) == MAPPER_Y;
            if !self.tuning_save_requested {
                self.save_status = Some("Select Actions > Save fighter settings".into());
            }
            self.changed();
        }
        self.pad_quarantine |= s.buttons & EDITOR_OWNED_BUTTONS;
        Some(s.consume(MAPPER_L | EDITOR_OWNED_BUTTONS))
    }
    /// Next visible fighter-setting row, wrapping; stays put when none is visible.
    pub(super) fn next_tuning_row(&self, forward: bool) -> usize {
        let mut row = self.tuning_row;
        let count = crate::fighters::fighter_tuning::COUNT;
        for _ in 0..count {
            row = cycle(row, count, forward);
            if self.tuning_group_visible(row) {
                return row;
            }
        }
        self.tuning_row
    }
    /// Updates the `adjust_tuning` state using the supplied inputs.
    pub(super) fn adjust_tuning(&mut self, increase: bool) {
        let i = self.tuning_row;
        let (lo, hi, step) = crate::fighters::fighter_tuning::Tuning::bounds(i);
        let value = self.tuning.0[i].unwrap_or(self.tuning_values[i]);
        self.tuning.0[i] = Some((value + if increase { step } else { -step }).clamp(lo, hi));
        self.recipes_edited("Unsaved fighter settings — hold L + Y to save");
    }
}
