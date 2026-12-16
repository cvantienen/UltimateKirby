//! Native request planning, shared manual history, and controller overlay commit.
use super::{
    manual_tools::ToolSamples,
    physical_menu::OverlayFrame,
    proposals::{winner_left_stick, Arbitration, PollGate},
    MapperPreparation,
};
use super::super::{ControllerRestore, Owner, State};
use kirby_assist_core::manual_controls::{ManualFrame, ManualOverlay, TurboOutput};
use kirby_assist_core::shared::native_input::ButtonTrace;

const LEFT_STICK_SIDE_FLICKS: u32 = (1 << 21) | (1 << 23);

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
    /// Canonical consumed button mask.
    consumed: u32,
    /// Button mask requested from the selected owner.
    pub(super) requested: u32,
    /// Button mask reserved as exclusively owned by the selected action.
    owned: u32,
    left_stick: Option<[f32; 2]>,
    right_stick: Option<[f32; 2]>,
}

/// Combines arbitration and sampled helper outputs into a native request.
pub(super) fn compose_native_request(
    frame: &OverlayFrame,
    gate: &PollGate,
    samples: &ToolSamples,
    arbitration: &Arbitration,
    prep: &mut MapperPreparation,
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
    let direction_flick_reserved = exclusive_sequence
        || selected.owned & kirby_assist_core::manual_controls::LEFT_STICK_DIRECTIONS == 0
        || matches!(winner, Some(Owner::Trip | Owner::Fair));
    let owned_direction_flick = !direction_flick_reserved;
    let walk_cap_flick = manual_walk_stick.is_some()
        && matches!(winner, None | Some(Owner::Ledge | Owner::Spacing))
        && selected.owned == 0;
    let consumed = kirby_assist_core::shared::native_input::sequence_flick_consumption(
        selected.owned,
        metadata.walking,
    ) | prep.menu_consumed
        | mask_if(
            winner != Some(Owner::Spacing) && owned_direction_flick || walk_cap_flick,
            LEFT_STICK_SIDE_FLICKS,
        );
    // A one-poll jump tap or a simultaneous attack + jump is interpreted by
    // the game's own bindings. Never synthesize a mapped short-hop flag.
    prep.feedback.manual_jump = winner == Some(Owner::Ledge)
        && selected.requested & kirby_assist_core::shared::native_input::SEQUENCE_JUMP_BUTTONS != 0;
    let posture_right = samples.posture.right_stick.filter(|_| winner == Some(Owner::Posture));
    let mut request = NativeRequest {
        consumed,
        requested: selected.requested,
        owned: selected.owned
            | mask_if(
                cancel_stick.is_some(),
                kirby_assist_core::manual_controls::RIGHT_STICK_DIRECTIONS,
            ),
        left_stick: winner_left_stick(arbitration, samples)
            .or_else(|| (winner == Some(Owner::Counter) || exclusive_sequence).then_some([0.; 2])),
        right_stick: cancel_stick
            .or(posture_right)
            .or_else(|| neutralize_right_stick.then_some([0.; 2])),
    };
    if winner == Some(Owner::Spacing)
        && request.owned & kirby_assist_core::shared::native_input::MAPPER_A != 0
    {
        let spacing_controls = if handoff_situation
            == kirby_assist_core::fighters::native_states::situation::AIR
        {
            kirby_assist_core::shared::native_input::spacing_air_controls
        } else {
            kirby_assist_core::shared::native_input::spacing_controls
        };
        let layout = frame.config.control_layout;
        let (buttons, left, right) = spacing_controls(
            layout,
            layout.unreserved_buttons(frame.physical.held, prep.menu_consumed),
            request.requested,
            request.left_stick.unwrap_or([0.; 2]),
            request.right_stick.unwrap_or([0.; 2]),
        );
        request.requested = buttons;
        request.left_stick = Some(left);
        request.right_stick = Some(right);
    }
    request
}

/// Runs the shared manual overlay over the physical input.
pub(super) fn apply_manual_overlay(
    state: &mut State,
    frame: &OverlayFrame,
    request: &NativeRequest,
) -> ManualFrame {
    let OverlayFrame {
        config,
        physical,
        physical_stick,
        ..
    } = *frame;
    let turbo_output = TurboOutput {
        stick: request.left_stick,
    };
    let NativeRequest {
        consumed: canonical_consumed,
        requested: canonical_requested,
        owned: canonical_owned,
        ..
    } = *request;
    let layout = config.control_layout;
    state
        .delivery
        .manual_overlay
        .get_or_insert_with(ManualOverlay::default)
        .apply_controls(
            physical,
            physical_stick,
            turbo_output,
            layout.physical_buttons(canonical_consumed),
            layout.physical_buttons(canonical_requested),
            layout.physical_owned_buttons(canonical_owned),
        )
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
