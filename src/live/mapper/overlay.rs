//! Native request planning, shared manual history, and controller overlay commit.
use super::*;

/// The button masks and stick packets the winning owner asks the native mapper to treat as its input.
#[derive(Clone, Copy)]
pub(super) struct NativeRequest {
    /// Canonical consumed button mask.
    pub(super) consumed: u32,
    /// Button mask requested from the selected owner.
    pub(super) requested: u32,
    /// Button mask reserved as exclusively owned by the selected action.
    pub(super) owned: u32,
    /// Optional C-stick packet required to cancel or replace native input.
    pub(super) cancel_stick: Option<[f32; 2]>,
}

/// Combines arbitration and sampled helper outputs into a native request.
pub(super) fn compose_native_request(
    state: &State,
    gate: &PollGate,
    samples: &ToolSamples,
    arbitration: &Arbitration,
    prep: &mut MapperPreparation,
) -> NativeRequest {
    let PollGate { fresh, .. } = *gate;
    let ToolSamples {
        manual_walk_stick,
        menu_consumed,
        posture: PostureSample { tilt_aiming, .. },
        ..
    } = *samples;
    let Arbitration {
        winner,
        selected,
        situation: handoff_situation,
        metadata,
        tech_press,
        tech_takeover,
        mash_takeover,
        ..
    } = *arbitration;
    // A held C-stick can otherwise inject an attack while
    // left-stick-only mashing. Block its digital aliases too.
    let blocked_stick_buttons = if mash_takeover {
        kirby_assist_core::manual_controls::RIGHT_STICK_DIRECTIONS
            | kirby_assist_core::manual_controls::STICK_CLICKS
    } else {
        0
    };
    let cancel_stick = metadata.cancel_right_stick(winner, selected, handoff_situation, fresh);
    // All manual tools share ONE final edge history. When
    // adding a tool, compose its requested/owned masks here
    // and decide its stick priority explicitly; do not write
    // another independent A/R/ZR history after this point.
    let sequence_walking = metadata.walking;
    let exclusive_sequence = kirby_assist_core::shared::native_input::fully_owned(selected.owned);
    let direction_flick_reserved = exclusive_sequence
        || selected.owned & kirby_assist_core::manual_controls::LEFT_STICK_DIRECTIONS == 0
        || mash_takeover
        || matches!(winner, Some(Owner::Trip | Owner::Fair))
        || winner == Some(Owner::Posture) && tilt_aiming;
    let owned_direction_flick = !direction_flick_reserved;
    let walk_cap_flick = manual_walk_stick.is_some()
        && matches!(winner, None | Some(Owner::Ledge | Owner::Spacing))
        && selected.owned == 0
        && !mash_takeover;
    let consumed = kirby_assist_core::shared::native_input::sequence_flick_consumption(
        selected.owned,
        sequence_walking,
    ) | menu_consumed
        | mask_if(
            winner != Some(Owner::Spacing) && owned_direction_flick || walk_cap_flick,
            LEFT_STICK_SIDE_FLICKS,
        );
    // A one-poll jump tap or a simultaneous attack + jump is interpreted by
    // the game's own bindings. Never synthesize a mapped short-hop flag.
    let requested = selected.requested;
    prep.feedback.manual_jump = winner == Some(Owner::Ledge)
        && requested & kirby_assist_core::shared::native_input::SEQUENCE_JUMP_BUTTONS != 0;
    let owned = selected.owned
        | mask_if(tech_takeover, state.survival.tech_output.owned_buttons())
        | mask_if(tech_press, MAPPER_ZR)
        | mask_if(
            cancel_stick.is_some(),
            kirby_assist_core::manual_controls::RIGHT_STICK_DIRECTIONS,
        )
        | blocked_stick_buttons;
    NativeRequest {
        consumed,
        requested,
        owned,
        cancel_stick,
    }
}

/// Runs the shared manual overlay over the physical input.
pub(super) fn apply_manual_overlay(
    state: &mut State,
    frame: &OverlayFrame,
    samples: &ToolSamples,
    request: &NativeRequest,
) -> ManualFrame {
    let OverlayFrame {
        config,
        physical,
        physical_stick,
        ..
    } = *frame;
    let turbo_output = samples.turbo_output;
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
    samples: &ToolSamples,
    arbitration: &Arbitration,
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
    let PostureSample {
        configured_c_stick, ..
    } = samples.posture;
    let Arbitration {
        winner,
        selected,
        mash_takeover,
        ..
    } = *arbitration;
    let cancel_stick = request.cancel_stick;

    let blocks_c_stick =
        kirby_assist_core::policies::move_input::blocks_physical_c_stick(selected.owned)
            || mash_takeover;
    let posture_c_stick = if winner == Some(Owner::Posture) {
        configured_c_stick.map(|(_, right)| right)
    } else {
        None
    };
    let right = cancel_stick
        .or(posture_c_stick)
        .or_else(|| {
            (blocks_c_stick || kirby_assist_core::shared::native_input::fully_owned(selected.owned))
                .then_some([0.; 2])
        })
        .unwrap_or(physical_right_stick);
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
