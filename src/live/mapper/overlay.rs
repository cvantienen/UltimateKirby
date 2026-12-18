//! Native request planning, shared manual history, and controller overlay commit.
use super::{
    manual_tools::ToolSamples,
    physical_menu::OverlayFrame,
    proposals::{winner_left_stick, Arbitration, PollGate},
    MapperPreparation,
};
use super::super::{ControllerRestore, Owner, State};
use kirby_assist_core::manual_controls::{ManualFrame, ManualOverlay};
use kirby_assist_core::shared::native_input::{ButtonTrace, MAPPER_LEFT_STICK_HORIZONTAL};
use kirby_assist_core::shared::observations::gameplay::ControllerOutput;

fn mask_if(condition: bool, mask: u32) -> u32 {
    if condition {
        mask
    } else {
        0
    }
}

/// The button masks and stick packets the winning owner asks the native mapper to treat as its input.
#[derive(Clone, Copy)]
pub(super) struct NativeRequest {
    owner: Option<Owner>,
    /// Canonical consumed button mask.
    consumed: u32,
    pub(super) output: ControllerOutput,
    right_stick: Option<[f32; 2]>,
}

/// Combines arbitration and sampled helper outputs into a native request.
pub(super) fn compose_native_request(
    gate: &PollGate,
    samples: &ToolSamples,
    arbitration: &Arbitration,
    prep: &MapperPreparation,
) -> NativeRequest {
    let PollGate { fresh, .. } = *gate;
    let manual_walk_stick = samples.manual_walk_stick;
    let Arbitration {
        winner,
        selected,
        situation: handoff_situation,
        metadata,
        neutralize_right_stick,
        ..
    } = *arbitration;
    let cancel_stick = metadata.cancel_right_stick(winner, selected, handoff_situation, fresh);
    let exclusive_sequence = kirby_assist_core::shared::native_input::fully_owned(selected.owned);
    let suppress_flick = !exclusive_sequence
        && selected.owned & kirby_assist_core::manual_controls::LEFT_STICK_DIRECTIONS != 0
        && !matches!(winner, Some(Owner::Trip | Owner::Fair | Owner::Spacing));
    let walk_cap_flick = manual_walk_stick.is_some()
        && kirby_assist_core::shared::controller::mode_rules::ModeRules::permits_walk(winner, selected);
    let consumed = kirby_assist_core::shared::native_input::sequence_flick_consumption(
        selected.owned,
        metadata.walking,
    ) | prep.menu_consumed
        | mask_if(suppress_flick || walk_cap_flick, MAPPER_LEFT_STICK_HORIZONTAL);
    let posture_right = samples.posture.right_stick.filter(|_| winner == Some(Owner::Posture));
    NativeRequest {
        owner: winner,
        consumed,
        output: ControllerOutput {
            owned: selected.owned | mask_if(
                cancel_stick.is_some(),
                kirby_assist_core::manual_controls::RIGHT_STICK_DIRECTIONS,
            ),
            stick: winner_left_stick(arbitration, samples)
                .or_else(|| (winner == Some(Owner::Counter) || exclusive_sequence).then_some([0.; 2])),
            ..selected
        },
        right_stick: cancel_stick
            .or(posture_right)
            .or_else(|| neutralize_right_stick.then_some([0.; 2])),
    }
}

/// Runs the shared manual overlay over the physical input.
pub(super) fn apply_manual_overlay(
    state: &mut State,
    frame: &OverlayFrame,
    request: &NativeRequest,
) -> ManualFrame {
    let OverlayFrame {
        physical,
        physical_stick,
        ..
    } = *frame;
    use kirby_assist_core::shared::native_input::MAPPER_X;
    // Damage bindings may share a stick-only DI/SDI report. Never add a
    // button to a tech, mash, or another owner's controller packet.
    let mut output = request.output;
    let jump = matches!(request.owner, None | Some(Owner::Safety))
        && output.owned == 0 && output.requested == 0
        && state.presentation.settings_menu.as_ref().is_some_and(|m| m.safety_jump_pressed());
    if jump {
        output.requested |= MAPPER_X;
        output.owned |= MAPPER_X;
    }
    let mut manual = state
        .delivery
        .manual_overlay
        .get_or_insert_with(ManualOverlay::default)
        .apply_for_owner(
            request.owner,
            physical,
            physical_stick,
            request.consumed,
            output,
        );
    if jump {
        // The button was remapped by the player. Keep the manual jump fence active.
        manual.owned_buttons &= !MAPPER_X;
    }
    manual
}

/// Publishes the final buttons and sticks into the native controller and records what to restore.
pub(super) unsafe fn commit_overlay(
    frame: &OverlayFrame,
    request: &NativeRequest,
    manual: &ManualFrame,
    modified: ButtonTrace,
    prep: &mut MapperPreparation,
) {
    let OverlayFrame {
        controller,
        physical,
        physical_stick,
        physical_right_stick,
        physical_triggers,
        ..
    } = *frame;
    let right = request.right_stick.unwrap_or(physical_right_stick);
    let saved = ControllerRestore {
        controller,
        physical,
        stick: physical_stick,
        right_stick: physical_right_stick,
        triggers: physical_triggers,
    };
    if saved.apply(modified, manual.stick, right, manual.owned_buttons) {
        prep.restore = Some(saved);
    }
}
