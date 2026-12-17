//! Physical manual-tool proposals: posture, damage sticks, Turbo, pivot, and Auto Walk.
use super::*;

/// Each manual tool's proposal for this poll, before owner arbitration.
#[derive(Clone, Copy)]
pub(super) struct ToolSamples {
    /// Turbo helper's left-stick proposal.
    pub(super) turbo_stick: Option<[f32; 2]>,
    /// Dash-pivot helper's left-stick proposal.
    pub(super) pivot_stick: Option<[f32; 2]>,
    /// Shared Auto Walk movement proposal.
    pub(super) manual_walk_stick: Option<[f32; 2]>,
    /// Snapshot of the current native action context.
    pub(super) manual_context: Option<ManualContext>,
    /// Posture helper output and targeting metadata.
    pub(super) posture: PostureSample,
    /// Directional influence, SDI, and selected damage-stick proposals.
    pub(super) damage: DamageStickSample,
}

/// Represents a sampled damage stick state, including DI, SDI, and damage stick inputs.
#[derive(Clone, Copy)]
pub(super) struct DamageStickSample {
    /// Directional influence output selected for the current sample.
    pub(super) di_stick: Option<[f32; 2]>,
    /// Smash directional influence output selected for the current sample.
    pub(super) sdi_stick: Option<[f32; 2]>,
    /// Exclusive damage-state stick output selected between DI and SDI.
    pub(super) damage_stick: Option<[f32; 2]>,
}

/// Controller axes proposed by idle crouch or an aimed manual tilt.
#[derive(Clone, Copy, Default)]
pub(super) struct PostureSample {
    pub(super) manual_tilt: bool,
    pub(super) right_stick: Option<[f32; 2]>,
    pub(super) output: ControllerOutput,
}

/// Samples configured posture assistance using copied physical and native input state.
fn sample_mapper_posture(
    state: &State,
    frame: &OverlayFrame,
    gate: &PollGate,
    manual_context: Option<ManualContext>,
) -> PostureSample {
    use kirby_assist_core::policies::posture::Posture;
    use kirby_assist_core::shared::native_input::SEQUENCE_JUMP_BUTTONS;

    let Some(context) = manual_context.filter(|_| gate.fresh && gate.manual_scope) else {
        return PostureSample::default();
    };
    let OverlayFrame {
        config,
        physical,
        physical_stick,
        physical_right_stick,
        ..
    } = *frame;
    let (idle_crouch, tilts) = state
        .presentation
        .settings_menu
        .as_ref()
        .and_then(|menu| menu.for_fighter(state.session_route.fighter_kind?))
        .map_or_else(|| (false, config.auto_tilt_settings(None)), |menu| menu.posture_modes(config));
    // Include physical jump inputs that the custom layout omits from shortcut policy.
    let jump = config.control_layout.takeover_buttons(physical.held) & SEQUENCE_JUMP_BUTTONS;
    let trace = ButtonTrace { held: gate.policy_buttons | jump, ..physical };
    if let Some(tilt) = Posture::aim_tilt(
        tilts,
        config.auto_turn_tilts_c_stick_tilt_mapping,
        trace,
        physical_stick,
        physical_right_stick,
        state.combat.posture_target,
        context,
    ) {
        return PostureSample {
            manual_tilt: true,
            right_stick: tilt.right,
            output: ControllerOutput {
                stick: Some(tilt.left),
                ..ControllerOutput::default()
            },
        };
    }
    let output = if idle_crouch
        && state.combat.posture_floor_safe
        && Posture::idle_buttons_clear(physical)
    {
        Posture::idle_crouch(
            trace.held,
            physical_stick,
            physical_right_stick,
            context,
        )
    } else {
        ControllerOutput::default()
    };
    PostureSample { output, ..PostureSample::default() }
}
/// Applies the shared movement-only cap while a manual L mode is held.
pub(super) fn manual_auto_walk(
    state: &State,
    frame: &OverlayFrame,
    gate: &PollGate,
    turbo_stick: Option<[f32; 2]>,
) -> Option<[f32; 2]> {
    if !gate.manual_scope
        || !gate.fresh
        || !state.combat.ledge_walk_ready
        || turbo_stick.is_some()
        || state
            .presentation
            .settings_menu
            .as_ref()
            .is_some_and(|menu| menu.preview_slot().is_some())
    {
        return None;
    }
    let spacing = state
        .presentation
        .settings_menu
        .as_ref()
        .is_some_and(|menu| menu.auto_spacing_held());
    // Spacing owns physical L and removes it from the ledge policy buttons.
    if !spacing && (!state.combat.ledge_active || gate.policy_buttons & MAPPER_L == 0) {
        return None;
    }
    let settings = state.presentation.settings_menu.as_ref().map_or_else(
        || settings_for_fighter(state.session_route.fighter_kind, frame.config.assist),
        |menu| menu.settings(state.session_route.fighter_kind, &frame.config.assist),
    );
    if !settings.auto_walk
        || !spacing && state.combat.ledge.output().stick.is_some()
        || spacing
            && (state.combat.spacing.output().controller.owned != 0
                || state.combat.spacing.output().controller.stick.is_some())
    {
        return None;
    }
    let percent = if spacing {
        settings.auto_walk_spacing_percent
    } else {
        settings.auto_walk_ledge_percent
    };
    let stick = kirby_assist_core::manual_controls::auto_walk_input(
        frame.physical_stick,
        frame.physical_right_stick,
        gate.policy_buttons,
        settings.grab_button,
        percent,
    )?;
    if !spacing {
        if let (Some((position, velocity)), Some(spot)) = (
            state.combat.ledge_walk_motion,
            state.combat.ledge_visits.walking_ledge(),
        ) {
            return Some(kirby_assist_core::manual_controls::stop_walk_at_ledge(
                stick,
                position,
                velocity,
                spot,
                settings.stand_distance,
            ));
        }
    }
    Some(stick)
}
/// Samples the damage stick inputs for the given state and configuration, handling DI, SDI, and damage trajectory considerations.
pub(super) fn sample_damage_sticks(
    state: &mut State,
    config: &Config,
    manual_scope: bool,
    fresh: bool,
    mash_stick: Option<[f32; 2]>,
    physical_stick: [f32; 2],
) -> DamageStickSample {
    let defaults = [config.auto_di.enabled, config.auto_sdi];
    let [di_enabled, sdi_enabled] = state
        .presentation
        .settings_menu
        .as_ref()
        .zip(state.session_route.fighter_kind)
        .map_or(defaults, |(menu, kind)| menu.damage_sticks(kind, defaults));
    let sdi_context = state.survival.sdi_context;
    let damage_enabled = kirby_assist_core::config::AUTO_DAMAGE_STICK_ENABLED;
    let sdi_enabled = damage_enabled && sdi_enabled && manual_scope && fresh;
    let di_context = state.survival.di_context;
    let damage_trajectory = state.survival.damage_trajectory;
    let di_stick = di_context.and_then(|context| {
        state
            .survival
            .di
            .get_or_insert_with(Default::default)
            .sample_exclusive_with_trajectory(
                kirby_assist_core::shared::survival::auto_di::Settings {
                    enabled: damage_enabled && di_enabled && manual_scope && fresh,
                    ..config.auto_di
                },
                context,
                damage_trajectory,
            )
    });
    if !damage_enabled || !di_enabled || di_context.is_none() || !manual_scope || !fresh {
        state.survival.di = None;
    }

    // A tech deadline can precede DI; ordinary tech/release
    // yields to launch DI. Losing modes cannot emit inputs
    // or consume a flick as though it had been delivered.
    let tech_owns = state.survival.tech_output.press || state.survival.tech_output.owns_guard;
    let sdi_stick = if sdi_enabled && di_stick.is_none() && !tech_owns && mash_stick.is_none() {
        let previous = state.delivery.last_mapped_stick.unwrap_or(physical_stick);
        sdi_context.and_then(|context| {
            state
                .survival
                .sdi
                .get_or_insert_with(SdiState::default)
                .sample_exclusive_with_previous(
                    sdi_enabled,
                    context,
                    state.survival.damage_safety,
                    previous,
                )
        })
    } else {
        state.survival.sdi = None;
        None
    };
    let damage_stick = damage_enabled.then(|| di_stick.or(sdi_stick)).flatten();
    if !sdi_enabled || sdi_context.is_none() {
        state.survival.sdi = None;
    }
    DamageStickSample {
        di_stick,
        sdi_stick,
        damage_stick,
    }
}

/// Samples the Turbo t-bag and dash-pivot helpers from the physical input.
pub(super) fn sample_turbo_and_pivot(
    state: &mut State,
    frame: &OverlayFrame,
    gate: &PollGate,
) -> (Option<[f32; 2]>, Option<[f32; 2]>) {
    let OverlayFrame {
        config,
        physical,
        physical_stick,
        physical_right_stick,
        ..
    } = *frame;
    let PollGate {
        policy_buttons,
        fresh,
        manual_scope,
        ..
    } = *gate;
    // Compose all native requests through ONE button history.
    // Independent overlays can disagree about a release when
    // tech, mash and ledge ownership switch on the same frame.
    // Read the trigger from PHYSICAL buttons, then consume
    // its taunt bits. Releasing returns the fresh physical
    // stick immediately, rather than forcing neutral.
    let Some(tick) = state.delivery.policy_tick else {
        state.combat.turbo = None;
        state.combat.dash_pivot = None;
        return (None, None);
    };
    let can_move = fresh && state.combat.turbo_ready;
    // The selected button binding alone activates Turbo t-bag.
    // L3 is not remapped to the L ledge-assist role.
    let turbo_held = policy_buttons & TURBO_TRIGGER != 0;
    let turbo_facing = state.combat.manual_context.map_or(1.0, |ctx| ctx.facing);
    let turbo_input_tick = state.delivery.raw_tick;
    let turbo_stick = state
        .combat
        .turbo
        .get_or_insert_with(TurboState::default)
        .sample_teabag(
            config.turbo,
            // Generate the next local input packet now;
            // never wait for delayed crouch acknowledgment.
            turbo_input_tick,
            turbo_held,
            turbo_facing,
            manual_scope,
            can_move,
        )
        .stick;
    // Bound directions are consumed by the menu adapter. Normal
    // directions pass through; no hard-coded B-reverse/trump.
    // L holds ledge trap; held Y runs its saved mode.
    // Changing tools releases the previous policy.
    // Stale observations still release automation ownership.
    let pivot_context = state.combat.manual_context.filter(|_| {
        fresh
            && manual_scope
            && turbo_stick.is_none()
            && physical.held & !kirby_assist_core::manual_controls::LEFT_STICK_DIRECTIONS == 0
            && physical_right_stick
                .iter()
                .all(|v| v.is_finite() && v.abs() <= 0.1)
    });
    if pivot_context.is_none() {
        state.combat.dash_pivot = None;
    }
    let pivot_stick = pivot_context.and_then(|context| {
        state
            .combat
            .dash_pivot
            .get_or_insert_with(Default::default)
            .sample(
                tick,
                context.status,
                context.situation,
                context.stopped,
                physical_stick,
            )
            .stick
    });
    (turbo_stick, pivot_stick)
}

/// Samples every manual tool for this poll: turbo, dash pivot, ledge walk, posture and damage sticks.
pub(super) fn sample_tools(
    state: &mut State,
    frame: &OverlayFrame,
    gate: &PollGate,
) -> ToolSamples {
    let OverlayFrame {
        config,
        physical_stick,
        ..
    } = *frame;
    let PollGate {
        fresh,
        manual_scope,
        mash_stick,
        ..
    } = *gate;
    let mut movement_gate = *gate;
    movement_gate.manual_scope &= state.presentation.settings_menu.as_ref()
        .is_none_or(|menu| menu.manual_assist());
    let (turbo_stick, mut pivot_stick) = sample_turbo_and_pivot(state, frame, &movement_gate);
    let manual_walk_stick = if gate.policy_buttons & (MAPPER_A | MAPPER_B) == 0 {
        manual_auto_walk(state, frame, &movement_gate, turbo_stick)
    } else {
        None
    };
    if manual_walk_stick.is_some() {
        pivot_stick = None;
    }
    let manual_context = state.combat.manual_context;
    let posture = sample_mapper_posture(state, frame, &movement_gate, manual_context);
    let damage = sample_damage_sticks(
        state,
        config,
        manual_scope,
        fresh,
        mash_stick,
        physical_stick,
    );
    ToolSamples {
        turbo_stick,
        pivot_stick,
        manual_walk_stick,
        manual_context,
        posture,
        damage,
    }
}
