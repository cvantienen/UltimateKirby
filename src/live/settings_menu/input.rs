//! Routes controller input into the menu without native reads or file I/O.
use super::{save, MenuPresets, MenuSelection};

#[derive(Clone, Copy)]
pub(super) struct RouteInput {
    pub(super) bindings_blocked: bool,
    pub(super) safety_jump: bool,
    pub(super) buttons: u32,
    pub(super) physical: u32,
    pub(super) layout: kirby_assist_core::shared::native_input::ControlLayout,
    pub(super) training: bool,
}

/// Keep physical binding edges intact, but never reserve Minus or open navigation.
pub(super) fn bindings_only(
    selection: &mut MenuSelection,
    options: &MenuPresets,
    input: RouteInput,
) -> u32 {
    use kirby_assist_core::shared::native_input::MAPPER_MINUS;
    selection.menu_hidden = true;
    selection.block_binding_starts(input.bindings_blocked);
    selection.preserve_safety_jump(input.safety_jump);
    selection.set_binding_input(input.physical, input.layout);
    selection.input_with_permissions(input.buttons & !MAPPER_MINUS, options, false, false)
        & !MAPPER_MINUS
}

/// Routes local edits and permits live recipe tests only in Training gameplay.
pub(super) fn route_input(
    selection: &mut MenuSelection,
    options: &MenuPresets,
    input: RouteInput,
) -> u32 {
    let RouteInput {
        bindings_blocked,
        safety_jump,
        buttons,
        physical,
        layout,
        training,
    } = input;
    // Scene permission was copied before the caller acquired STATE. Do
    // not call native game functions from this locked menu adapter.
    selection.block_binding_starts(bindings_blocked);
    selection.preserve_safety_jump(safety_jump);
    selection.set_binding_input(physical, layout);
    let choices_before = (selection.choices, selection.recipe_revision);
    let consumed = if selection.waits_for_save(save::busy())
        && selection.editing_allowed() && selection.preview_allowed() == training
    {
        selection.wait_for_save(buttons)
    } else {
        selection.input_with_permissions(buttons, options, true, training)
    };
    if !training
        && !bindings_blocked
        && selection.preview_slot.is_some_and(|slot| !slot.is_button())
    {
        selection.preview_slot = None;
    }
    // capture_binding_input already refreshed these once. Repeat only when
    // this menu input actually changed a choice or its recipe metadata.
    if choices_before != (selection.choices, selection.recipe_revision) {
        selection.refresh_native_bindings(options);
    }
    consumed
}
