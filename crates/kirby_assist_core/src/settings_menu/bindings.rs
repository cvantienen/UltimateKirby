//! Fighter-specific sequences and explicitly assigned reaction toggle groups.
use super::*;

use crate::config::button_bindings::Builtin;
use crate::manual_controls::TURBO_TRIGGER;
use crate::sequence_config::{Action, Sequence};
use crate::shared::native_input::ControlLayout;
use crate::shared::native_input::MAPPER_STICK_CLICKS;
use crate::shared::native_input::{SEQUENCE_GRAB_BUTTONS, SEQUENCE_JUMP_BUTTONS};

/// `BUTTON_MASK` is a configuration value used by the Smash runtime.
pub const BUTTON_MASK: u32 = MAPPER_X | MAPPER_Y | MAPPER_DPAD_BUTTONS | MAPPER_STICK_CLICKS;

/// A literal one-frame jump input. Damage/tech safety routes it as input
/// instead of replacing the safety owner with a tape.
fn is_single_jump_tape(s: &Sequence) -> bool {
    s.start_delay == 0
        && !s.ground_only
        && !s.while_held
        && !s.reaction.active()
        && matches!(
            s.actions(),
            [Action::Input { buttons, stick, frames: 1, .. }]
                if *buttons != 0
                    && *buttons & !SEQUENCE_JUMP_BUTTONS == 0
                    && *stick == [0.; 2]
        )
}

impl MenuSelection {
    pub fn ledge_trump_held(&self) -> bool {
        self.physical_hold_active(self.trump_sources)
    }
    /// The selected L mode runs only during a physical L hold in gameplay.
    pub fn auto_spacing_held(&self) -> bool {
        !self.spacing_disabled && self.l_spacing_selected && self.physical_hold_active(MAPPER_L)
    }
    pub fn l_spacing_selected(&self) -> bool {
        self.l_spacing_selected
    }
    pub fn counter_held(&self) -> bool {
        !self.counter_disabled && (self.physical_hold_active(self.counter_sources)
            || self.latched_toggle_active(self.counter_toggle_sources, self.counter_toggled))
    }
    /// Observe releases and menu controls without queuing a held binding.
    pub fn block_binding_starts(&mut self, blocked: bool) {
        self.binding_starts_blocked = blocked;
        self.binding_safety_jump = false;
    }
    /// Ordinary jump inputs must remain bufferable during damage/tech safety.
    /// Other custom tapes remain blocked and cannot replace that safety owner.
    pub fn preserve_safety_jump(&mut self, enabled: bool) {
        self.binding_safety_jump = enabled;
    }
    /// Record physical sources before gameplay aliases are combined.
    pub fn set_binding_input(&mut self, physical: u32, layout: ControlLayout) {
        self.binding_input = Some((physical, layout));
    }
    /// Actual manual gameplay roles after custom bindings. Automatic rule
    /// buttons are explicit commands to their own rule, not manual jump intent.
    pub fn manual_native_actions(&self, _p: &MenuPresets) -> u32 {
        let physical = self.binding_layout.unreserved_buttons(
            self.binding_physical,
            self.binding_sources,
        );
        self.native_buttons(self.binding_layout.policy_buttons(physical))
            & (MAPPER_A | MAPPER_B | MAPPER_R | SEQUENCE_JUMP_BUTTONS)
    }
}

impl MenuSelection {
    pub(super) fn latched_toggle_active(&self, sources: u32, toggled: bool) -> bool {
        sources != 0 && toggled && !self.cancel_pending
    }
    pub(super) fn physical_hold_active(&self, sources: u32) -> bool {
        !self.cancel_pending
            && (!self.binding_starts_blocked || sources & (self.counter_sources | MAPPER_L) != 0)
            && (self.binding_physical
                & sources
                & !(self.button_latch | self.pad_quarantine))
                != 0
    }
    pub(super) fn release_recipe_hold_if_interrupted(&mut self) {
        let physical = self.binding_physical;
        let exclusive = MAPPER_X | MAPPER_Y | MAPPER_DPAD_BUTTONS | self.binding_sources;
        let hold_ended = self.held_binding.is_some_and(|slot| {
            physical & slot.button() == 0
                || physical & MAPPER_PLUS != 0
                || (!self.menu_navigation()
                    && (physical & self.ledge_assist_sources != 0
                        || (physical & exclusive).count_ones() != 1))
        });
        if hold_ended {
            self.changed();
        }
    }

    /// Refresh roles after toggles, then
    /// consider recipe starts. Unavailable held keys must release before rearming.
    pub(super) fn process_bindings(
        &mut self,
        p: &MenuPresets,
        available: bool,
        quarantined: u32,
    ) -> u32 {
        let physical = self.binding_physical;
        let exclusive = MAPPER_X | MAPPER_Y | MAPPER_DPAD_BUTTONS | self.binding_sources;
        self.activate_builtin_toggles_on_physical_press(available, quarantined);
        self.refresh_native_bindings(p);
        let sequences =
            self.activate_recipes_on_clean_physical_press(p, available, quarantined, exclusive);
        if !available {
            self.binding_ready &= !(physical & BUTTON_MASK);
            return self.builtin_consumed;
        }
        sequences | self.builtin_consumed
    }
    pub(super) fn activate_builtin_toggles_on_physical_press(
        &mut self,
        available: bool,
        quarantined: u32,
    ) {
        let source = self.binding_physical;
        let source_pressed = self.binding_pressed;
        let swap_sources = self.l_swap_sources;
        let counter_sources = self.counter_toggle_sources;
        let eligible = available
            && !self.binding_starts_blocked
            && !self.cancel_pending
            && !self.menu_navigation()
            && source & (MAPPER_MINUS | MAPPER_PLUS | self.ledge_assist_sources) == 0
            && (source & BUTTON_MASK).count_ones() == 1;
        let clean_toggle_press = |sources: u32| {
            eligible && sources & source_pressed != 0 && sources & source & !quarantined != 0
        };
        let swap_eligible = available
            && !self.cancel_pending
            && !self.menu_navigation()
            && source & (MAPPER_MINUS | MAPPER_PLUS) == 0
            && (source & BUTTON_MASK).count_ones() == 1;
        if swap_eligible
            && swap_sources
                & source_pressed
                & source
                & !quarantined
                != 0
        {
            self.cancel_pending |= self.preview_slot.is_some()
                || self.held_binding.is_some()
                || source & MAPPER_L != 0;
            self.content_changed();
            self.preview_slot = None;
            self.held_binding = None;
            self.l_spacing_selected = !self.l_spacing_selected;
            self.binding_roles_stamp = None;
        }
        if clean_toggle_press(counter_sources) {
            self.counter_toggled = !self.counter_toggled;
        }
    }
    /// Own every button bound to a literal recipe and start the one pressed
    /// cleanly. Returns the owned logical buttons.
    pub(super) fn activate_recipes_on_clean_physical_press(
        &mut self,
        p: &MenuPresets,
        available: bool,
        quarantined: u32,
        exclusive: u32,
    ) -> u32 {
        let physical = self.binding_physical;
        let can_start = available
            && !self.binding_starts_blocked
            && !self.menu_navigation()
            && physical & (MAPPER_MINUS | MAPPER_PLUS) == 0
            && physical & (MAPPER_L | self.counter_sources | self.ledge_assist_sources) == 0
            && (physical & exclusive).count_ones() == 1;
        let mut bound = 0;
        for slot in PresetSlot::BUTTONS {
            let button = slot.button();
            if self.preview_slot == Some(slot) {
                bound |= button;
                continue;
            }
            if self.binding_safety_jump && self.single_jump_sources & button != 0 {
                bound |= button;
                continue; // Safety routes this literal one-frame jump as input, not a tape.
            }
            // Identity-only checks: never copy/format a full recipe per poll.
            if self.recipe_sources & button == 0 {
                continue;
            }
            bound |= button;
            if can_start
                && self.binding_ready & button != 0
                && quarantined & button == 0
                && physical & button != 0
                && self.binding_pressed & button != 0
            {
                self.start_recipe_binding(p, slot);
            }
        }
        bound
    }
    /// Starts the binding.
    pub(super) fn start_recipe_binding(&mut self, p: &MenuPresets, slot: PresetSlot) {
        self.changed();
        self.menu_preview_active = false;
        self.preview_slot = Some(slot);
        self.button_latch |= slot.button();
        let index = self.runtime_choice_index(slot);
        let hold = if self.menu_preview_disabled {
            self.runtime_source(p, slot, index).is_some_and(|source| source.sequence().while_held)
        } else {
            self.editor.as_ref().and_then(|editor| editor.while_held((slot as usize, index)))
                .unwrap_or_else(|| self.source(p, slot, index).is_some_and(|source| source.sequence().while_held))
        };
        if hold {
            self.held_binding = Some(slot);
        }
    }
}

impl MenuSelection {
    pub(super) fn capture_binding_input(&mut self, buttons: u32, p: &MenuPresets) {
        let (physical, layout) = self
            .binding_input
            .take()
            .unwrap_or((buttons, ControlLayout::Default));
        self.binding_layout = layout;
        self.binding_physical = physical;
        self.binding_pressed = physical & !self.binding_previous.unwrap_or(physical);
        self.binding_previous = Some(physical);
        self.binding_ready |= !physical & BUTTON_MASK;
        self.refresh_native_bindings(p);
        if self.binding_starts_blocked {
            self.binding_ready &= !physical;
            let continuing_hop = if self.binding_safety_jump {
                self.single_jump_sources
            } else {
                0
            };
            self.button_latch |= physical & BUTTON_MASK & !continuing_hop & !self.counter_sources;
        }
        if self.binding_safety_jump {
            self.button_latch &= !(physical & self.single_jump_sources);
        }
    }
}

impl MenuSelection {
    /// `None` when the selected choice is unavailable, `Some(None)` for a recipe.
    pub(super) fn selected_builtin(
        &self,
        p: &MenuPresets,
        slot: PresetSlot,
    ) -> Option<Option<Builtin>> {
        self.runtime_source(p, slot, self.runtime_choice_index(slot))
            .map(|source| source.builtin())
    }
    pub fn refresh_native_bindings(&mut self, p: &MenuPresets) {
        let stamp = (
            self.choices,
            self.recipe_revision,
            self.binding_safety_jump,
            self.uses_recipe_drafts(),
        );
        if self.binding_roles_stamp == Some(stamp) {
            return;
        }
        self.binding_roles_stamp = Some(stamp);
        #[cfg(test)]
        {
            self.binding_roles_rebuilds += 1;
        }
        self.ledge_assist_sources = 0;
        self.turbo_sources = 0;
        self.trump_sources = 0;
        self.l_swap_sources = 0;
        self.counter_sources = 0;
        let previous_toggles = self.counter_toggle_sources;
        self.counter_toggle_sources = 0;
        self.binding_sources = 0;
        self.recipe_sources = 0;
        self.single_jump_sources = 0;
        self.builtin_consumed = MAPPER_L;
        if !self.l_spacing_selected && !self.held_ledge_disabled {
            self.ledge_assist_sources = MAPPER_L;
        }
        for slot in PresetSlot::BUTTONS {
            let button = slot.button();
            let Some(kind) = self.selected_builtin(p, slot) else {
                continue;
            };
            let sources = match kind {
                Some(Builtin::Normal) => continue,
                Some(Builtin::LedgeAssist) if self.held_ledge_disabled => continue,
                Some(Builtin::LedgeAssist) => &mut self.ledge_assist_sources,
                Some(Builtin::TurboTeabag) => &mut self.turbo_sources,
                Some(Builtin::LedgeTrump) => &mut self.trump_sources,
                Some(Builtin::LModeSwap) => &mut self.l_swap_sources,
                Some(Builtin::Counter | Builtin::CounterToggle) if self.counter_disabled => continue,
                Some(Builtin::Counter) => &mut self.counter_sources,
                Some(Builtin::CounterToggle) => &mut self.counter_toggle_sources,
                None => {
                    // Validate only when roles change. An unfinished recipe
                    // must not claim its physical button or suspend assists.
                    let Some(sequence) = self.runtime_recipe_snapshot(
                        p, slot, self.runtime_choice_index(slot),
                    ) else { continue };
                    if choices::is_blank(&sequence) || sequence.reaction.active()
                        || crate::policies::reaction_rules::validate_response(sequence).is_err()
                    {
                        continue;
                    }
                    self.recipe_sources |= button;
                    self.binding_sources |= button;
                    if self.binding_safety_jump && is_single_jump_tape(&sequence) {
                        self.single_jump_sources |= button;
                        self.builtin_consumed |= button;
                    }
                    continue;
                }
            };
            *sources |= button;
            self.binding_sources |= button;
            self.builtin_consumed |= button;
        }
        // A newly assigned toggle must wait for its own press. Keep an active
        // group only while at least one existing toggle remains assigned.
        if previous_toggles & self.counter_toggle_sources == 0 {
            self.counter_toggled = false;
        }
    }
    fn safety_jump_sources(&self) -> u32 {
        if !self.binding_safety_jump || self.menu_navigation()
            || self.binding_physical & (MAPPER_MINUS | MAPPER_PLUS) != 0
        {
            return 0;
        }
        self.single_jump_sources & self.binding_physical & !(self.button_latch | self.pad_quarantine)
    }

    /// Held sources signal manual intent, but only a fresh press sends a one-poll jump.
    pub fn safety_jump_pressed(&self) -> bool {
        self.binding_pressed & self.safety_jump_sources() != 0
    }

    /// Canonical inputs for existing helpers only. Physical game inputs are
    /// untouched until the final overlay consumes the chosen binding source.
    pub fn native_buttons(&self, buttons: u32) -> u32 {
        let mut result = buttons & !(MAPPER_L | TURBO_TRIGGER | self.binding_sources);
        // R and Y share Grab in policy input. Resolve their reservations separately.
        if self.binding_sources & SEQUENCE_GRAB_BUTTONS != 0 {
            result &= !SEQUENCE_GRAB_BUTTONS;
            if self.binding_physical & SEQUENCE_GRAB_BUTTONS & !self.binding_sources != 0 {
                result |= MAPPER_R;
            }
        }
        let reserved = if self.menu_navigation() {
            MENU_STICK_CLICK | MENU_L3 | MAPPER_DPAD_BUTTONS
        } else {
            0
        };
        let latched = self.button_latch | self.pad_quarantine;
        if self.safety_jump_sources() != 0 {
            result |= MAPPER_X;
        }
        // The source always comes from the captured PHYSICAL trace. Using an
        // already-routed logical button here can remap it a second time.
        for (dest, sources, blocked) in [
            (MAPPER_L, self.ledge_assist_sources, reserved),
            (TURBO_TRIGGER, self.turbo_sources, reserved | latched),
        ] {
            if dest == MAPPER_L && self.l_spacing_selected {
                continue;
            }
            if self.binding_physical & sources & !blocked != 0 {
                result |= dest;
            }
        }
        result
    }
}
