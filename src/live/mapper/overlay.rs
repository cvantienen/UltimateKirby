//! Native request planning, shared manual history, and controller overlay commit.
use super::*;

/// Publishes copied configuration labels without deriving preferences from proposals.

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
    /// Whether the winning sequence is currently in a walking action.
    pub(super) sequence_walking: bool,
    /// Whether the sequence has exclusive native stick ownership.
    pub(super) exclusive_sequence: bool,
}

/// The C-stick packet to force this poll: a grounded Grab release, or the
/// winning script's own stick while its input is current.
pub(super) fn cancel_right_stick(
    state: &State,
    winner: Option<Owner>,
    selected: ControllerOutput,
    situation: i32,
    fresh: bool,
) -> Option<[f32; 2]> {
    if winner == Some(Owner::Spacing)
        && selected.owned & kirby_assist_core::shared::native_input::MAPPER_A == 0
    {
        return None;
    }
    if let Some(release) = grab_release_right_stick(selected, situation) {
        return Some(release);
    }
    if fresh && winner == Some(Owner::Counter) {
        return Some([0.; 2]);
    }
    let current = fresh
        && match winner {
            Some(Owner::RollRead | Owner::OptionRead) => selected.owned != 0,
            Some(Owner::OutOfShield) => state.survival.oos_output.owned != 0,
            Some(Owner::Ledge | Owner::Spacing | Owner::Defense) => true,
            _ => false,
        };
    current.then(|| owner_right_stick(state, winner)).flatten()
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
        turbo_output,
        manual_walk_stick,
        menu_consumed,
        posture: PostureSample { tilt_aiming, .. },
        ..
    } = *samples;
    let Arbitration {
        winner,
        selected,
        situation: handoff_situation,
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
    let cancel_stick = cancel_right_stick(state, winner, selected, handoff_situation, fresh);
    // All manual tools share ONE final edge history. When
    // adding a tool, compose its requested/owned masks here
    // and decide its stick priority explicitly; do not write
    // another independent A/R/ZR history after this point.
    let sequence_walking = match winner {
        Some(Owner::Ledge) => state
            .combat
            .ledge
            .as_ref()
            .and_then(LedgeTrap::requested_walk_stick)
            .is_some(),
        Some(Owner::RollRead) => state
            .combat
            .rule_engine
            .as_ref()
            .is_some_and(|r| r.walking()),
        // A moving grab retains raw horizontal input; it is not a file Walk.
        Some(Owner::OutOfShield) => false,
        Some(Owner::OptionRead) => state
            .survival
            .spot_dodge
            .as_ref()
            .is_some_and(|s| s.walking()),
        Some(Owner::Spacing) => false,
        _ => false,
    };
    let exclusive_sequence = selected.owned & kirby_assist_core::shared::native_input::GAMEPLAY_BUTTONS
        == kirby_assist_core::shared::native_input::GAMEPLAY_BUTTONS;
    if exclusive_sequence {
        prep.reserved_dpad |= kirby_assist_core::shared::native_input::MAPPER_DPAD_BUTTONS;
    }
    let direction_flick_reserved = exclusive_sequence
        || selected.owned & kirby_assist_core::manual_controls::LEFT_STICK_DIRECTIONS == 0
        || mash_takeover
        || matches!(winner, Some(Owner::Trip | Owner::Fair))
        || winner == Some(Owner::Posture) && tilt_aiming;
    let owned_direction_flick = !direction_flick_reserved;
    let walk_cap_flick = manual_walk_stick.is_some()
        && turbo_output.stick == manual_walk_stick
        && selected.owned == 0
        && !mash_takeover;
    let consumed = kirby_assist_core::shared::native_input::sequence_flick_consumption(
        selected.owned,
        sequence_walking,
    ) | prep.reserved_dpad
        | menu_consumed
        | mask_if(
            winner != Some(Owner::Spacing) && (owned_direction_flick || walk_cap_flick),
            LEFT_STICK_SIDE_FLICKS,
        );
    let requested =
        kirby_assist_core::shared::native_input::selected_requests(selected.owned, selected.requested, 0);
    // Deliver the native jump pulse through the same raw
    // history as every other simulated input. The final
    // mapped flag supplements this path; it does not replace it.
    if exclusive_sequence {
        prep.adjustments.automatic_request = Some(requested);
    }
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
    // Keep source consumption above; only the final taunt
    // filter yields to an explicitly owned sequence D-pad.
    prep.reserved_dpad = kirby_assist_core::manual_controls::sequence_taunt_reservation(
        prep.reserved_dpad,
        selected.requested,
        selected.owned,
    );
    NativeRequest {
        consumed,
        requested,
        owned,
        cancel_stick,
        sequence_walking,
        exclusive_sequence,
    }
}

/// Runs the shared manual overlay over the physical input.
pub(super) fn apply_manual_overlay(
    state: &mut State,
    frame: &OverlayFrame,
    samples: &ToolSamples,
    arbitration: &Arbitration,
    request: &NativeRequest,
) -> ManualFrame {
    let OverlayFrame {
        config,
        physical,
        physical_stick,
        ..
    } = *frame;
    let turbo_output = samples.turbo_output;
    let Arbitration {
        winner, tech_press, ..
    } = *arbitration;
    let NativeRequest {
        consumed: canonical_consumed,
        requested: canonical_requested,
        owned: canonical_owned,
        ..
    } = *request;
    if tech_press && !state.delivery.last_mapped_guard {
        state
            .delivery
            .manual_overlay
            .get_or_insert_with(ManualOverlay::default)
            .rearm_tech_guard(config.control_layout.physical_buttons(MAPPER_ZR), physical);
    }
    let manual = state
        .delivery
        .manual_overlay
        .get_or_insert_with(ManualOverlay::default)
        .apply_reaction_controls(
            physical,
            physical_stick,
            turbo_output,
            config.control_layout.physical_buttons(canonical_consumed),
            config.control_layout.physical_buttons(canonical_requested),
            config
                .control_layout
                .physical_owned_buttons(canonical_owned),
            matches!(
                winner,
                Some(
                    Owner::RollRead
                        | Owner::OptionRead
                        | Owner::GrabDodge
                        | Owner::OutOfShield
                        | Owner::Reflect
                        | Owner::Counter
                        | Owner::Trip
                        | Owner::Fair
                        | Owner::Ledge
                        | Owner::Defense
                        | Owner::Trump
                        | Owner::Spacing
                )
            ),
        );
    manual
}

/// Chooses the analog sticks and final-button adjustments the mapper hook applies after native mapping.
pub(super) fn plan_stick_overlay(
    frame: &OverlayFrame,
    gate: &PollGate,
    samples: &ToolSamples,
    arbitration: &Arbitration,
    request: &NativeRequest,
    manual: &ManualFrame,
    prep: &mut MapperPreparation,
) {
    let OverlayFrame { config, .. } = *frame;
    let PollGate {
        fresh,
        manual_scope,
        ..
    } = *gate;
    let ToolSamples {
        turbo_output,
        turbo_stick,
        manual_walk_stick,
        ..
    } = *samples;
    let Arbitration {
        winner, selected, ..
    } = *arbitration;
    let NativeRequest {
        requested: canonical_requested,
        cancel_stick,
        sequence_walking,
        exclusive_sequence,
        ..
    } = *request;
    let adjustments = &mut prep.adjustments;
    adjustments.release_guard = fresh
        && manual_scope
        && !arbitration.tech_takeover
        && !arbitration.tech_press
        && canonical_requested & kirby_assist_core::shared::native_input::SEQUENCE_GUARD_INPUTS == 0
        && !physical_held(
            config,
            manual.buttons,
            kirby_assist_core::shared::native_input::MAPPER_ZR,
        )
        && !physical_held(
            config,
            manual.buttons,
            kirby_assist_core::shared::native_input::MAPPER_R,
        );
    if fresh && manual_scope && winner == Some(Owner::Counter) {
        adjustments.left_stick = Some(selected.stick.unwrap_or([0.; 2]));
        adjustments.right_stick = Some([0.; 2]);
        adjustments.literal_request = Some(canonical_requested);
    }
    if fresh && manual_scope && winner == Some(Owner::Spacing) && selected.owned != 0 {
        adjustments.left_stick = selected.stick;
        let owns_attack = selected.owned & kirby_assist_core::shared::native_input::MAPPER_A != 0;
        adjustments.right_stick = if owns_attack { cancel_stick } else { None };
        let cstick = owns_attack && cancel_stick.is_some_and(|stick| stick != [0.; 2]);
        adjustments.spacing_attack = owns_attack.then_some((
            selected.requested & kirby_assist_core::shared::native_input::MAPPER_A != 0 || cstick,
            selected.stick.unwrap_or([0.; 2]),
            cancel_stick.unwrap_or([0.; 2]),
        ));
    }
    if fresh
        && manual_scope
        && (sequence_walking || matches!(winner, Some(Owner::Posture | Owner::Spacing)))
    {
        adjustments.left_stick = selected.stick.or(manual_walk_stick);
    }
    if fresh && manual_scope && winner == Some(Owner::Posture) {
        if let Some((_, right)) = samples.posture.configured_c_stick {
            adjustments.right_stick = Some(right);
        }
    }
    // Built-in analog outputs must survive the native
    // mapper's flick/history filtering just like file Walk.
    if fresh
        && manual_scope
        && (winner == Some(Owner::Turbo) && turbo_stick.is_some()
            || (winner == Some(Owner::Ledge) || winner.is_none())
                && selected.owned == 0
                && manual_walk_stick.is_some()
                && turbo_output.stick == manual_walk_stick)
    {
        adjustments.left_stick = turbo_output.stick;
    }
    // Preserve the selected literal A packet, including directional
    // smashes and one-frame presses. Plan metadata used to retain
    // only neutral multi-frame holds, losing A while the stick survived.
    adjustments.attack_hold = fresh
        && manual_scope
        && matches!(
            winner,
            Some(Owner::Ledge | Owner::RollRead | Owner::OutOfShield | Owner::OptionRead)
        )
        && selected.owned & kirby_assist_core::shared::native_input::MAPPER_A != 0
        && selected.requested & kirby_assist_core::shared::native_input::MAPPER_A != 0
        && physical_held(
            config,
            manual.buttons,
            kirby_assist_core::shared::native_input::MAPPER_A,
        );
    // Forward all exclusive sequence axes identically. Drift
    // and Run must not depend on the native mapper retaining
    // an analog value after physical flick history was masked.
    if let Some(stick) =
        kirby_assist_core::shared::native_input::exclusive_sequence_stick(selected.owned, selected.stick)
    {
        adjustments.left_stick = Some(stick);
    }
    if exclusive_sequence {
        adjustments.right_stick = Some(cancel_stick.unwrap_or([0.; 2]));
    }
    if fresh
        && manual_scope
        && exclusive_sequence
        && winner.is_some()
        && winner != Some(Owner::Counter)
    {
        adjustments.literal_request = Some(
            [
                kirby_assist_core::shared::native_input::MAPPER_A,
                kirby_assist_core::shared::native_input::MAPPER_B,
                kirby_assist_core::shared::native_input::MAPPER_R,
                kirby_assist_core::shared::native_input::MAPPER_ZR,
            ]
            .into_iter()
            .fold(0, |mask, button| {
                mask | mask_if(
                    canonical_requested & selected.owned & button != 0
                        && physical_held(config, manual.buttons, button),
                    button,
                )
            }),
        );
    }
}

/// Publishes the final buttons and sticks into the native controller and records what to restore.
pub(super) unsafe fn commit_overlay(
    state: &mut State,
    frame: &OverlayFrame,
    _gate: &PollGate,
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
        physical_autorepeat,
        physical_triggers,
        ..
    } = *frame;
    prep.publication = state.session_route.associated_object.map(|object| {
        (
            state.session_route.observation_sequence,
            state.delivery.raw_tick,
            object,
        )
    });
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
    state.delivery.last_output_buttons = modified.held;

    // Mutation is confined to the verified controller
    // fields, after policy evaluation. This is software
    // input before user button mapping, not a physical HID
    // report transmitted by a Pro Controller.
    write_trace(controller, modified);
    (*controller).left_stick_x = manual.stick[0];
    (*controller).left_stick_y = manual.stick[1];
    let triggers = kirby_assist_core::shared::native_input::owned_trigger_axes(
        physical_triggers,
        manual.clear_autorepeat,
    );
    (*controller).left_trigger = triggers[0];
    (*controller).right_trigger = triggers[1];
    // Action-owning sequences suppress competing C-stick
    // attacks. The facing helper only angles an existing
    // physical tilt or a converted A-button tilt; restore both sticks afterward.
    let blocks_c_stick =
        kirby_assist_core::policies::move_input::blocks_physical_c_stick(selected.owned) || mash_takeover;
    let posture_c_stick = if winner == Some(Owner::Posture) {
        configured_c_stick.map(|(_, right)| right)
    } else {
        None
    };
    if let Some(stick) = cancel_stick
        .or(posture_c_stick)
        .or_else(|| blocks_c_stick.then_some([0.; 2]))
    {
        (*controller).right_stick_x = stick[0];
        (*controller).right_stick_y = stick[1];
    }
    // Repeat flags can otherwise leak a held side-taunt
    // even after held/pressed/released words were consumed.
    (*controller).autorepeat[0] &= !manual.clear_autorepeat;
    prep.restore = Some(ControllerRestore {
        controller,
        physical,
        stick: physical_stick,
        right_stick: physical_right_stick,
        autorepeat: physical_autorepeat,
        triggers: physical_triggers,
    });
}
