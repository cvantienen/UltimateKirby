//! Input-driven editor tools only; no game queries, files, workers or execution changes.
#[path = "editor_copy.rs"]
mod copy;
use super::*;
use crate::manual_controls::{DPAD_LEFT, DPAD_RIGHT, DPAD_UP};
use crate::policies::ledge_trap::DPAD_DOWN;
use crate::settings_menu::RecipePanel;

#[derive(Clone, Copy)]
pub(super) enum Modal {
    Buttons {
        slot: usize,
        item: usize,
    },
    Copy {
        group: usize,
        item: usize,
    },
    #[cfg(test)]
    Tools {
        slot: usize,
        item: usize,
    },
    Delete {
        slot: usize,
    },
    Picker {
        slot: usize,
        group: usize,
        item: usize,
    },
}
named_enum! {
    /// The same ordered tools drive the compact actions and the full editor.
    pub(in crate::settings_menu) enum Tool {
        InsertBefore => "Insert before",
        InsertAfter => "Insert after",
        Duplicate => "Duplicate step",
        MoveUp => "Move up",
        MoveDown => "Move down",
        Delete => "Delete step",
        Undo => "Undo last edit",
        CopyRecipe => "Use sequence or template",
        CopyStep => "Copy step",
        PasteBefore => "Paste step before",
        PasteAfter => "Paste step after",
    }
}

const NO_ROOM: &str = "All 32 slots are occupied; remove a step first";
pub(super) const GROUPS: &[&str] = &[
    "Attacks",
    "Jumps",
    "Specials",
    "Shield / dodge / grab",
    "Movement / facing",
    "Custom inputs / taps / clear",
    "Conditions / checks",
    "Facing branches",
    "Saved inputs",
    "Favorites",
    "Recent actions",
];
const SAVED_INPUTS_GROUP: usize = 8;
const FAVORITES: usize = 9;
const RECENT: usize = 10;
const TEMPLATE_GROUP: usize = crate::fighters::fighter_profiles::presets::PresetSlot::COUNT;
const COPY_GROUPS: &[&str] = &{
    use crate::fighters::fighter_profiles::presets::PresetSlot;
    let mut labels = ["Generic templates"; TEMPLATE_GROUP + 1];
    let mut i = 0;
    while i < TEMPLATE_GROUP {
        let slot = PresetSlot::ALL[i];
        labels[i] = match slot {
            PresetSlot::Neutral => "Neutral getup",
            PresetSlot::Jump => "Ledge jump",
            PresetSlot::Roll => "Ledge roll",
            PresetSlot::Attack => "Getup attack",
            PresetSlot::Drop => "Ledge drop",
            _ => slot.label(),
        };
        i += 1;
    }
    labels
};
const DPAD: u32 = DPAD_UP | DPAD_DOWN | DPAD_LEFT | DPAD_RIGHT;
/// Picker category of a preset action.
pub(super) fn group(action: Action) -> usize {
    match action {
        Action::Check { .. } | Action::Range(_) => 6,
        Action::IfFacingLedge { .. }
        | Action::IfFacingOpponent { .. }
        | Action::ElseFacing
        | Action::EndFacing => 7,
        Action::ShieldUntilBlock(_) | Action::ShieldUntilManual => 3,
        Action::Tap { .. } | Action::Controller { .. } => 5,
        Action::Face(_)
        | Action::Walk { .. }
        | Action::Run { .. }
        | Action::LedgePosition { .. }
        | Action::Approach { .. }
        | Action::Chase { .. }
        | Action::Drift { .. } => 4,
        Action::Input { buttons, .. } | Action::OpponentInput { buttons, .. } => {
            if buttons & crate::shared::native_input::SEQUENCE_JUMP_BUTTONS != 0 {
                1
            } else if buttons == MAPPER_B {
                2
            } else if buttons & crate::shared::native_input::SEQUENCE_GUARD_INPUTS != 0 {
                3
            } else if buttons == 0 {
                4
            } else if buttons == MAPPER_A {
                0
            } else {
                5
            }
        }
        Action::CStick { .. } => 0,
        _ => 5,
    }
}
pub(super) fn candidates(recipe: &Recipe, category: usize) -> Vec<usize> {
    let ledge_free = |action: Action| !recipe.sequence.reaction.active() || !action.needs_ledge();
    if category == SAVED_INPUTS_GROUP {
        return (PRESETS.len()..PRESETS.len() + recipe.imported.len())
            .filter(|kind| ledge_free(recipe.action_for(*kind)))
            .collect();
    }
    PRESETS
        .iter()
        .enumerate()
        .filter_map(|(i, (_, action))| {
            (group(*action) == category && ledge_free(*action)).then_some(i)
        })
        .collect()
}
fn vertical(pad: u32) -> bool {
    pad == DPAD_UP || pad == DPAD_DOWN
}
/// Move `item` through `count` entries on Up/Down, wrapping at both ends.
fn step_item(item: usize, count: usize, nav: u32) -> usize {
    if nav & DPAD_DOWN != 0 {
        cycle(item, count, true)
    } else if nav & DPAD_UP != 0 {
        cycle(item, count, false)
    } else {
        item
    }
}
/// Horizontal navigation skips empty groups and resets the item; vertical navigation wraps it.
fn navigate_group(
    group: usize,
    item: usize,
    groups: usize,
    items: usize,
    nav: u32,
    has_entries: impl Fn(usize) -> bool,
) -> (usize, usize) {
    if nav & (DPAD_LEFT | DPAD_RIGHT) == 0 {
        return (group, step_item(item, items, nav));
    }
    let mut next = group;
    for _ in 0..groups {
        next = cycle(next, groups, nav & DPAD_RIGHT != 0);
        if has_entries(next) {
            return (next, 0);
        }
    }
    (group, 0)
}
/// Replacing a move keeps its configured hold. Until-takeover (0 frames)
/// transfers only to another shield button input.
fn carry_hold(old: Action, new: &mut Action) {
    let held = match old {
        Action::Input { frames, .. }
        | Action::OpponentInput { frames, .. }
        | Action::Controller { frames, .. } => frames,
        Action::ShieldUntilManual => 0,
        _ => return,
    };
    match new {
        Action::Input { buttons, frames, .. } => {
            *frames = if held == 0 && *buttons != MAPPER_ZR { 4 } else { held }
        }
        Action::OpponentInput { frames, .. } | Action::Controller { frames, .. } => {
            *frames = if held == 0 { 4 } else { held }
        }
        _ => {}
    }
}
impl RecipeEditor {
    pub fn close_commands(&mut self) {
        self.modal = None;
        self.return_modal = None;
        self.command_hold.reset();
        self.clear_copy();
    }
    pub fn clear_copy(&mut self) {
        self.insert_source = false;
        self.copy_sources = Vec::new();
        self.copy_templates = Vec::new();
        self.copy_request = None;
    }
    pub fn tool_title(&self) -> Option<&'static str> {
        Some(match self.modal? {
            Modal::Picker { group, .. } => GROUPS[group],
            Modal::Copy { group, .. } => COPY_GROUPS[group],
            #[cfg(test)]
            Modal::Tools { .. } => "Step tools",
            Modal::Buttons { .. } => "Button combination",
            Modal::Delete { .. } => "Delete step?",
        })
    }

    pub fn confirm_label(&self) -> &'static str {
        match self.modal {
            Some(Modal::Picker { .. }) => "Use selected action",
            Some(Modal::Copy { .. }) if self.insert_source => "Insert after step",
            Some(Modal::Copy { .. }) => "Copy selected sequence",
            #[cfg(test)]
            Some(Modal::Tools { item, .. }) => Tool::ALL[item].token(),
            Some(Modal::Buttons { .. }) => "Toggle selected button",
            Some(Modal::Delete { .. }) => "Delete step",
            None => "Apply selection",
        }
    }

    pub fn command_active(&self) -> bool {
        self.modal.is_some()
    }
    pub(in crate::settings_menu) fn picker_slot(&self) -> Option<usize> {
        match self.modal {
            Some(Modal::Picker { slot, .. } | Modal::Buttons { slot, .. }) => Some(slot),
            _ => None,
        }
    }

    pub(super) fn focused_field(&self, key: (usize, usize)) -> Option<Field> {
        let recipe = self.recipes.get(&key)?;
        Some(focus(&fields(recipe), self.cursor))
    }
    fn selected_slot(&self, key: (usize, usize)) -> Option<usize> {
        field_slot(self.focused_field(key)?)
    }
    /// Open a tool, restarting the d-pad repeat timer.
    fn open(&mut self, modal: Modal) {
        self.modal = Some(modal);
        self.command_hold.reset();
    }
    /// Close the open tool and its parent; copy lists and repeat state are left alone.
    fn dismiss(&mut self) {
        self.modal = None;
        self.return_modal = None;
    }
    fn open_empty_picker(&mut self, recipe_key: (usize, usize), slot: usize) {
        let Some(recipe) = self.recipes.get(&recipe_key) else { return };
        let group = [FAVORITES, RECENT].into_iter()
            .find(|&group| !self.picker_items(recipe, group).is_empty())
            .unwrap_or(0);
        self.open(Modal::Picker { slot, group, item: 0 });
    }

    fn append_slot(&self, key: (usize, usize)) -> Option<usize> {
        let recipe = self.recipes.get(&key)?;
        let len = usize::from(recipe.sequence.len);
        let mut used = 0;
        let mut next = 0;
        for slot in 0..len {
            if !recipe.unused(slot) {
                next = slot + 1;
                used += usize::from(recipe.before[slot] != 0)
                    + usize::from(recipe.sequence.actions[slot] != Action::Empty);
            }
        }
        (next < MAX_ACTIONS && used < MAX_ACTIONS).then_some(next)
    }

    fn open_picker(&mut self, key: (usize, usize), slot: usize) {
        let Some(recipe) = self.recipes.get(&key) else {
            return;
        };
        if slot >= usize::from(recipe.sequence.len) || recipe.sequence.actions[slot] == Action::Empty {
            self.open_empty_picker(key, slot);
            return;
        }
        let kind = current_preset(recipe, slot).unwrap_or(recipe.kinds[slot]);
        let category = if kind >= PRESETS.len() { SAVED_INPUTS_GROUP } else { group(PRESETS[kind].1) };
        let item = candidates(recipe, category).iter().position(|k| *k == kind).unwrap_or(0);
        self.open(Modal::Picker { slot, group: category, item });
    }
    fn field_index(&self, key: (usize, usize), target: Field) -> Option<usize> {
        let recipe = self.recipes.get(&key)?;
        fields(recipe).iter().position(|f| *f == target)
    }
    fn focus_slot(&mut self, key: (usize, usize), slot: usize) {
        if self.recipes.contains_key(&key) {
            self.cursor = self.field_index(key, Field::Kind(slot)).unwrap_or(0);
        }
    }
    fn commit_command(&mut self, key: (usize, usize), next: Recipe, focus: usize, message: &str) -> bool {
        if !self.commit_edit(key, next) {
            if self.limited {
                self.last_edit = Some("Too many expanded steps; undo or remove a step first".into());
            }
            return false;
        }
        self.last_edit = Some(message.into());
        self.focus_slot(key, focus);
        true
    }
    fn undo_edit(&mut self, key: (usize, usize)) -> bool {
        self.history_edit(key, false)
    }

    fn history_edit(&mut self, key: (usize, usize), redo: bool) -> bool {
        let (source, destination) =
            if redo { (&mut self.redo, &mut self.undo) } else { (&mut self.undo, &mut self.redo) };
        let Some(index) = source.iter().rposition(|u| u.0 == key) else {
            self.last_edit = Some("No previous edit for this recipe".into());
            return false;
        };
        let Some(mut snapshot) = source.remove(index) else {
            return false;
        };
        let Some(current) = self.recipes.get_mut(&key) else {
            return false;
        };
        // A save may have occurred since the snapshot was taken.
        snapshot.1.modified = true;
        snapshot.1.edited |= current.changed_steps(&snapshot.1);
        std::mem::swap(&mut snapshot.1, current);
        if destination.len() == 16 {
            destination.pop_front();
        }
        destination.push_back(snapshot);
        self.compact_steps = false;
        self.range_start = None;
        self.cursor = self.cursor.min(fields(current).len() - 1);
        self.limited = false;
        self.last_edit = Some(if redo { "Edit restored" } else { "Undid the previous edit" }.into());
        true
    }
    fn structural(&mut self, key: (usize, usize), slot: usize, tool: Tool) -> bool {
        if tool == Tool::Undo {
            return self.undo_edit(key);
        }
        let Some(mut next) = self.recipes.get(&key).cloned() else {
            return false;
        };
        let len = usize::from(next.sequence.len);
        let focus = match tool {
            Tool::InsertBefore | Tool::InsertAfter | Tool::Duplicate => {
                let at = if tool == Tool::InsertBefore { slot } else { slot + 1 };
                let step = if tool == Tool::Duplicate { next.step(slot) } else { (Action::Empty, 0, 0) };
                if !next.insert_step(at, step, at < len) {
                    self.limited = true;
                    self.last_edit = Some(NO_ROOM.into());
                    return false;
                }
                at
            }
            Tool::MoveUp | Tool::MoveDown => {
                let other = if tool == Tool::MoveUp {
                    slot.checked_sub(1)
                } else {
                    (slot + 1 < len).then_some(slot + 1)
                };
                let Some(other) = other else {
                    return false;
                };
                if next.step(slot) == next.step(other) {
                    return false;
                }
                next.sequence.actions.swap(slot, other);
                next.before.swap(slot, other);
                next.kinds.swap(slot, other);
                other
            }
            Tool::Delete => {
                next.remove_step(slot);
                slot.min(usize::from(next.sequence.len) - 1)
            }
            _ => return false,
        };
        self.commit_command(key, next, focus, tool.token())
    }
    /// True when the held vertical d-pad direction is due to auto-repeat.
    fn command_repeat(&mut self, pad: u32) -> bool {
        self.command_hold.step(if vertical(pad) { pad } else { 0 })
    }
    /// Some = input owned by editor tools, (rebuild UI, recipe changed).
    pub fn command_input(&mut self, key: (usize, usize), buttons: u32, pressed: u32) -> Option<(bool, bool)> {
        if let Some(modal) = self.modal {
            return self.modal_input(key, modal, buttons, pressed);
        }
        if pressed & MAPPER_A == 0 {
            return None;
        }
        self.compact_steps = false;
        match self.focused_field(key)? {
            Field::Buttons(slot) => self.open(Modal::Buttons { slot, item: 0 }),
            Field::Kind(slot) => self.open_picker(key, slot),
            _ => return None,
        }
        Some((true, false))
    }
    pub(in crate::settings_menu) fn edit_actions(
        &self, key: (usize, usize), preview: bool, paste: bool,
    ) -> Vec<&'static str> {
        let Some(recipe) = self.recipes.get(&key) else { return Vec::new() };
        // Resolve the cursor once for the whole toolbar, not once per command.
        let field = focus(&fields(recipe), self.cursor);
        let slot = field_slot(field);
        let previous = slot != Some(0);
        let next = slot.is_none_or(|i| i + 1 < usize::from(recipe.sequence.len));
        let mut actions = Vec::new();
        if matches!(field, Field::Kind(_) | Field::Buttons(_)) { actions.push("Confirm focused item"); }
        actions.push("Save sequence");
        if self.append_slot(key).is_some() { actions.push("Add step"); }
        if preview { actions.push("Test / stop sequence"); }
        if previous { actions.push("Previous step"); }
        if next { actions.push("Next step"); }
        actions.push("Steps");
        if self.compact_steps || slot.is_some() { actions.push("Sequence settings"); }
        if self.redo.iter().any(|entry| entry.0 == key) { actions.push("Redo"); }
        if slot.is_some() {
            actions.push(if self.range_start.is_some() { "Copy range" } else { "Mark range" });
            actions.push("Insert template");
        }
        actions.push("Copy sequence");
        if paste { actions.push("Paste sequence"); }
        if recipe.modified { actions.push("Revert steps"); }
        for tool in Tool::ALL {
            let available = match tool {
                Tool::Undo => self.undo.iter().any(|entry| entry.0 == key),
                Tool::CopyRecipe => true,
                _ if slot.is_none() => false,
                Tool::MoveUp => previous,
                Tool::MoveDown => next,
                Tool::PasteBefore | Tool::PasteAfter => self.step_clipboard.is_some(),
                _ => true,
            };
            if available { actions.push(tool.token()); }
        }
        actions
    }

    pub(in crate::settings_menu) fn apply_tool(&mut self, key: (usize, usize), name: &str) -> Option<bool> {
        if name == "Add step" {
            let slot = self.append_slot(key)?;
            // Leave the draft and cursor untouched until the picker is confirmed.
            self.open_empty_picker(key, slot);
            return Some(false);
        }
        if name == "Mark range" || name == "Copy range" {
            self.copy_range(key, self.selected_slot(key)?);
            return Some(false);
        }
        if name == "Insert template" {
            self.selected_slot(key)?;
            self.clear_copy();
            self.copy_request = Some(CopyRequest::List);
            self.insert_source = true;
            self.open(Modal::Copy { group: TEMPLATE_GROUP, item: 0 });
            return Some(false);
        }
        if name == "Redo" {
            return Some(self.history_edit(key, true));
        }
        if name == "Clear step" {
            let slot = self.selected_slot(key)?;
            let mut next = self.recipes.get(&key)?.clone();
            next.sequence.actions[slot] = Action::Empty;
            next.kinds[slot] = 0;
            return Some(self.commit_command(key, next, slot, "Action cleared, delay retained"));
        }
        let tool = Tool::from_token(name)?;
        let slot = match tool {
            Tool::Undo => return Some(self.undo_edit(key)),
            Tool::CopyRecipe => 0,
            _ => self.selected_slot(key)?,
        };
        Some(self.run_tool(key, slot, tool))
    }

    fn run_tool(&mut self, key: (usize, usize), slot: usize, tool: Tool) -> bool {
        match tool {
            Tool::Delete => {
                self.open(Modal::Delete { slot });
                false
            }
            Tool::CopyStep => {
                if self.copy_step(key, slot) {
                    self.close_commands();
                }
                false
            }
            Tool::PasteBefore | Tool::PasteAfter => {
                let changed = self.paste_step(key, slot, tool == Tool::PasteAfter);
                if changed {
                    self.close_commands();
                }
                changed
            }
            Tool::CopyRecipe => {
                self.clear_copy();
                self.return_modal = self.modal;
                self.copy_request = Some(CopyRequest::List);
                self.open(Modal::Copy { group: key.0, item: 0 });
                false
            }
            _ => {
                let changed = self.structural(key, slot, tool);
                if changed {
                    self.dismiss();
                }
                changed
            }
        }
    }

    #[cfg(test)]
    pub fn open_step_tools(&mut self, key: (usize, usize)) -> Option<()> {
        // Test harness simulates entering the step list before opening tools.
        if self.selected_slot(key).is_none() {
            self.jump_step(key, true)?;
        }
        let slot = self.selected_slot(key)?;
        self.open(Modal::Tools { slot, item: 0 });
        Some(())
    }
    /// From a sequence-level row, jump to the first or last step.
    pub fn jump_step(&mut self, key: (usize, usize), forward: bool) -> Option<()> {
        let recipe = self.recipes.get(&key)?;
        let len = usize::from(recipe.sequence.len);
        let next = match (field_slot(focus(&fields(recipe), self.cursor)), forward) {
            (None, true) => 0,
            (None, false) => len - 1,
            (Some(slot), true) => (slot + 1).min(len - 1),
            (Some(slot), false) => slot.saturating_sub(1),
        };
        self.focus_slot(key, next);
        Some(())
    }
    fn modal_input(
        &mut self,
        key: (usize, usize),
        modal: Modal,
        buttons: u32,
        pressed: u32,
    ) -> Option<(bool, bool)> {
        if pressed & MAPPER_B != 0 {
            self.modal = self.return_modal.take();
            self.clear_copy();
            self.command_hold.reset();
            return Some((true, false));
        }
        let pad = buttons & DPAD;
        let repeat = self.command_repeat(pad);
        let confirm = pressed & MAPPER_A != 0;
        // The one d-pad direction pressed (or repeating) this frame.
        let nav = if !confirm && pad.count_ones() == 1 && (pressed & pad != 0 || repeat) { pad } else { 0 };
        if !confirm && nav == 0 {
            return Some((false, false));
        }
        match modal {
            Modal::Delete { slot } => {
                let changed = confirm && self.structural(key, slot, Tool::Delete);
                if changed {
                    self.dismiss();
                }
                Some((confirm, changed))
            }
            Modal::Buttons { slot, item } => {
                let item = step_item(item, INPUT_BUTTONS.len(), nav);
                let toggle = confirm || nav & (DPAD_LEFT | DPAD_RIGHT) != 0;
                self.buttons_modal(key, slot, item, toggle)
            }
            Modal::Copy { group, item } => self.copy_modal(group, item, confirm, nav),
            #[cfg(test)]
            Modal::Tools { slot, item } => {
                let changed = if confirm {
                    self.run_tool(key, slot, Tool::ALL[item])
                } else {
                    let item = step_item(item, Tool::ALL.len(), nav);
                    self.modal = Some(Modal::Tools { slot, item });
                    false
                };
                Some((true, changed))
            }
            Modal::Picker { slot, group, item } => {
                self.picker_modal(key, slot, group, item, confirm, nav)
            }
        }
    }
    fn buttons_modal(
        &mut self,
        key: (usize, usize),
        slot: usize,
        item: usize,
        toggle: bool,
    ) -> Option<(bool, bool)> {
        let mut changed = false;
        if toggle {
            let mut next = self.recipes.get(&key)?.clone();
            let action = &mut next.sequence.actions[slot];
            let Some(buttons) = buttons_mut(action) else {
                return Some((true, false));
            };
            *buttons ^= INPUT_BUTTONS[item].0;
            if *buttons == 0 {
                // Stick-only input cannot hold until manual takeover.
                if let Some((frames, _)) = frames_mut(action) {
                    if *frames == 0 {
                        *frames = 4;
                    }
                }
            }
            changed = self.commit_command(key, next, slot, "Changed buttons; kept axes and delay");
            if let Some(i) = self.field_index(key, Field::Buttons(slot)) {
                self.cursor = i;
            }
        }
        self.modal = Some(Modal::Buttons { slot, item });
        Some((true, changed))
    }
    /// Copies the modal.
    fn copy_modal(&mut self, group: usize, item: usize, confirm: bool, nav: u32) -> Option<(bool, bool)> {
        let count = self.copy_count(group);
        if confirm && count > 0 {
            let item = item.min(count - 1);
            self.copy_request = if group == TEMPLATE_GROUP {
                Some(CopyRequest::Template(item))
            } else {
                self.copy_sources_in(group).nth(item).map(|s| CopyRequest::Recipe(s.slot, s.index))
            };
            return Some((true, false));
        }
        let (group, item) =
            navigate_group(group, item, COPY_GROUPS.len(), count, nav, |g| self.copy_count(g) > 0);
        self.modal = Some(Modal::Copy { group, item });
        Some((true, false))
    }
    fn picker_items(&self, recipe: &Recipe, group: usize) -> Vec<usize> {
        let items = match group {
            FAVORITES => &self.favorites,
            RECENT => &self.recent,
            _ => return candidates(recipe, group),
        };
        items
            .iter()
            .copied()
            .filter(|&i| !recipe.sequence.reaction.active() || !PRESETS[i].1.needs_ledge())
            .collect()
    }

    fn highlighted_preset(&self, key: (usize, usize)) -> Option<usize> {
        let Modal::Picker { group, item, .. } = self.modal? else {
            return None;
        };
        let i = *self.picker_items(self.recipes.get(&key)?, group).get(item)?;
        (i < PRESETS.len() && PRESETS[i].1 != Action::Empty).then_some(i)
    }

    pub(in crate::settings_menu) fn favorite_command(&self, key: (usize, usize)) -> Option<&'static str> {
        let i = self.highlighted_preset(key)?;
        Some(if self.favorites.contains(&i) { "Remove favorite" } else { "Add favorite" })
    }

    pub(in crate::settings_menu) fn toggle_favorite(&mut self, key: (usize, usize)) {
        let Some(i) = self.highlighted_preset(key) else {
            return;
        };
        if let Some(index) = self.favorites.iter().position(|&v| v == i) {
            self.favorites.remove(index);
            if let Some(Modal::Picker { group: FAVORITES, slot, .. }) = self.modal {
                self.open_picker(key, slot);
            }
        } else {
            self.favorites.push(i);
        }
    }

    fn picker_modal(
        &mut self,
        key: (usize, usize),
        slot: usize,
        group: usize,
        item: usize,
        confirm: bool,
        nav: u32,
    ) -> Option<(bool, bool)> {
        let recipe = self.recipes.get(&key)?;
        let available = self.picker_items(recipe, group);
        if confirm && !available.is_empty() {
            let kind = available[item.min(available.len() - 1)];
            return self.apply_kind(key, slot, kind);
        }
        let (group, item) = navigate_group(group, item, GROUPS.len(), available.len(), nav, |g| {
            !self.picker_items(recipe, g).is_empty()
        });
        self.modal = Some(Modal::Picker { slot, group, item });
        Some((true, false))
    }
    fn apply_kind(&mut self, key: (usize, usize), slot: usize, kind: usize) -> Option<(bool, bool)> {
        let recipe = self.recipes.get(&key)?;
        if kind < PRESETS.len() && PRESETS[kind].1 != Action::Empty {
            self.recent.retain(|&i| i != kind);
            self.recent.insert(0, kind);
            self.recent.truncate(8);
        }
        let extending = slot >= usize::from(recipe.sequence.len);
        let previous = if extending { Action::Empty } else { recipe.sequence.actions[slot] };
        let mut action = recipe.action_for(kind);
        if previous == action
            || !extending && (current_preset(recipe, slot) == Some(kind)
                || recipe.kinds[slot] == kind && matches!(previous, Action::Controller { .. }))
        {
            self.dismiss();
            return Some((true, false));
        }
        if kind < PRESETS.len() && !matches!(action, Action::Input { buttons: MAPPER_X, .. }) {
            carry_hold(previous, &mut action);
        }
        let mut next = recipe.clone();
        let adding = extending || recipe.unused(slot);
        if extending {
            next.sequence.len = (slot + 1) as u8;
            next.before[slot] = 0;
        }
        next.kinds[slot] = kind;
        next.sequence.actions[slot] = action;
        let message = if adding { "Step added" } else { "Changed action; kept its delay" };
        let changed = self.commit_command(key, next, slot, message);
        if changed {
            self.compact_steps = false;
            self.dismiss();
        }
        Some((true, changed))
    }
    pub fn command_panel(&self, key: (usize, usize)) -> Option<RecipePanel> {
        let modal = self.modal?;
        let recipe = self.recipes.get(&key)?;
        let mut panel = RecipePanel::default();
        match modal {
            Modal::Delete { slot } => {
                panel.body.push(format!("Delete step {}: {}?", slot + 1, action_name(recipe, slot)));
            }
            Modal::Buttons { slot, item } => buttons_panel(&mut panel, recipe, slot, item),
            Modal::Copy { group, item } => self.copy_panel(&mut panel, group, item),
            #[cfg(test)]
            Modal::Tools { slot, item } => tools_panel(&mut panel, recipe, slot, item),
            Modal::Picker { slot, group, item } => {
                picker_panel(&mut panel, recipe, slot, group, item, self.picker_items(recipe, group))
            }
        }
        if let Some(message) = &self.last_edit {
            panel.footer.push(message.clone());
        }
        Some(panel)
    }
    fn copy_panel(&self, panel: &mut RecipePanel, group: usize, item: usize) {
        panel.header.push("COPY RECIPE / GENERIC TEMPLATE".into());
        panel.source_owned = true;
        group_header(panel, COPY_GROUPS, group);
        if group == TEMPLATE_GROUP {
            for (i, name) in self.copy_templates.iter().enumerate() {
                numbered_row(panel, i, item, name);
            }
        } else {
            for (i, source) in self.copy_sources_in(group).enumerate() {
                numbered_row(panel, i, item, &source.name);
            }
        }
        if panel.body.is_empty() {
            panel.body.push("No configured source recipes in this category".into());
        } else {
            panel.focus = Some(item);
        }
        panel.footer.extend([
            "Left/Right: Category | Up/Down: Recipe".into(),
            "Actions: Confirm to copy, Back to cancel".into(),
            "Keeps destination name and button activation. Undo available.".into(),
        ]);
    }
}

fn group_header(panel: &mut RecipePanel, names: &[&str], group: usize) {
    panel.header.push(format!("< {} >  {}/{}", names[group], group + 1, names.len()));
}
fn numbered_row(panel: &mut RecipePanel, i: usize, item: usize, text: impl std::fmt::Display) {
    let marker = if i == item { "> " } else { "" };
    panel.push_body(
        format!("{marker}{:02}  {text}", i + 1),
        super::super::PanelWidget::Action { label: text.to_string() },
    );
}
fn buttons_panel(panel: &mut RecipePanel, recipe: &Recipe, slot: usize, item: usize) {
    panel.header.push(format!("STEP {:02} | BUTTON COMBINATION", slot + 1));
    let mask = input_buttons(recipe.sequence.actions[slot]).unwrap_or(0);
    for (i, (bit, name)) in INPUT_BUTTONS.iter().enumerate() {
        panel.push_body(
            format!(
                "{}[{}] {name}",
                if i == item { "> " } else { "  " },
                if mask & bit != 0 { "x" } else { " " }
            ),
            super::super::PanelWidget::Toggle { label: (*name).into(), enabled: mask & bit != 0 },
        );
    }
    panel.focus = Some(item);
    panel.footer.extend([
        "Up/Down: button | Left/Right: toggle".into(),
        "Any combination; none = sticks only. Uses normal configured mappings.".into(),
    ]);
}
#[cfg(test)]
fn tools_panel(panel: &mut RecipePanel, recipe: &Recipe, slot: usize, item: usize) {
    panel.header.push(format!("STEP {:02} | {}", slot + 1, action_name(recipe, slot)));
    panel.header.push("STEP TOOLS".into());
    for (i, tool) in Tool::ALL.into_iter().enumerate() {
        let name = tool.token();
        panel.push_body(
            format!("{}{name}", if i == item { "> " } else { "  " }),
            super::super::PanelWidget::Action { label: name.into() },
        );
    }
    panel.focus = Some(item);
    panel.footer.push("Up/Down: Tool | Actions: Confirm focused item, Back".into());
}
fn picker_panel(
    panel: &mut RecipePanel,
    recipe: &Recipe,
    slot: usize,
    group: usize,
    item: usize,
    items: Vec<usize>,
) {
    panel.header.push(format!("CHOOSE ACTION | STEP {:02}", slot + 1));
    group_header(panel, GROUPS, group);
    for (i, kind) in items.into_iter().enumerate() {
        match PRESETS.get(kind) {
            Some((_, Action::Empty)) => numbered_row(panel, i, item, "Clear action (keep delay)"),
            Some((_, Action::Check { condition: Condition::EnemyWithin, .. })) => {
                numbered_row(panel, i, item, "Distance at most (<=)")
            }
            Some((_, Action::Check { condition: Condition::EnemyOutside, .. })) => {
                numbered_row(panel, i, item, "Distance at least (>=)")
            }
            Some((_, Action::Range(RangeCheck::FighterGrabRange))) => {
                numbered_row(panel, i, item, "Wait for horizontal grab reach")
            }
            Some((name, _)) => numbered_row(panel, i, item, name),
            None => numbered_row(
                panel,
                i,
                item,
                format_args!("Saved: {}", describe_action(recipe.action_for(kind))),
            ),
        }
    }
    if panel.body.is_empty() {
        panel.body.push("No imported inputs in this recipe".into());
    } else {
        panel.focus = Some(item);
    }
    panel.footer.push("Left/Right: Group | Up/Down: Action".into());
}

#[cfg(test)]
#[path = "../../tests/unit/settings_menu_editor_commands.rs"]
mod tests;

#[cfg(test)]
#[path = "../../tests/unit/settings_menu_editor_commands_reaction_copy.rs"]
mod reaction_copy_tests;

#[cfg(test)]
#[path = "../../tests/unit/settings_menu_editor_commands_menu_audit.rs"]
mod menu_audit_tests;
