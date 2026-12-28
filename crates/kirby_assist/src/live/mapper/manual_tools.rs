//! Physical manual-tool proposals: posture, damage sticks, Turbo and pivot.
use super::*;

/// Each manual tool's proposal for this poll, before owner arbitration.
#[derive(Clone, Copy)]
pub(super) struct ToolSamples {
    /// Turbo helper's left-stick proposal.
    pub(super) turbo_stick: Option<[f32; 2]>,
    /// Dash-pivot helper's left-stick proposal.
    pub(super) pivot_stick: Option<[f32; 2]>,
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
    state: &mut State,
    frame: &OverlayFrame,
    gate: &PollGate,
    manual_context: Option<ManualContext>,
) -> PostureSample {
    use kirby_assist_core::assistance::posture::Posture;

    let Some(context) = manual_context.filter(|_| gate.fresh && gate.manual_scope) else {
        state.combat.tilt_turn = Default::default();
        return PostureSample::default();
    };
    let OverlayFrame { config, physical, physical_stick, physical_right_stick, .. } = *frame;
    let (idle_crouch, tilts) = state
        .presentation
        .settings_menu
        .as_ref()
        .and_then(|menu| menu.for_fighter(state.session_route.fighter_kind?))
        .map_or_else(Default::default, |menu| menu.posture_modes());
    // A menu binding can consume a physical edge before gameplay.
    let trace = ButtonTrace {
        held: gate.policy_buttons,
        pressed: config.control_layout.policy_buttons(physical.pressed) & gate.policy_buttons,
        previous: config.control_layout.policy_buttons(physical.previous),
        released: config.control_layout.policy_buttons(physical.released) & !gate.policy_buttons,
    };
    if let Some(output) = state.combat.tilt_turn.sample(
        state.delivery.raw_tick, tilts, config.auto_turn_tilts_c_stick_tilt_mapping,
        trace, physical_stick, physical_right_stick, state.combat.posture_target, context,
    ) {
        return PostureSample { manual_tilt: true, right_stick: Some([0.; 2]), output };
    }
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
            output: ControllerOutput { stick: Some(tilt.left), ..ControllerOutput::default() },
        };
    }
    let output = if idle_crouch && state.combat.posture_floor_safe && Posture::idle_buttons_clear(physical) {
        Posture::idle_crouch(trace.held, physical_stick, physical_right_stick, context)
    } else {
        ControllerOutput::default()
    };
    PostureSample { output, ..PostureSample::default() }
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
    let local = state.session_route.observed_object;
    let survival = &mut state.survival;
    let di_enabled = di_enabled && manual_scope && fresh;
    let di_stick = if let Some(context) = survival.di_context.filter(|c| di_enabled && Some(c.object) == local) {
        survival.di.get_or_insert_with(Default::default).sample_launch(
            kirby_assist_core::assistance::survival::auto_di::Settings { enabled: true, ..config.auto_di },
            context,
            survival.damage_trajectory,
            survival.sdi_context.map_or(f32::from(config.sequence_input_delay_frames), |c| c.input_delay),
        )
    } else {
        survival.di = None;
        None
    };

    // A losing SDI proposal must not consume a flick as though it was delivered.
    let tech_owns = survival.tech_output.press || survival.tech_output.owns_guard;
    let sdi_allowed = sdi_enabled && manual_scope && fresh;
    let sdi_stick = if let Some(context) = survival.sdi_context.filter(|c| sdi_allowed && Some(c.object) == local) {
        // A higher-priority safety packet interrupts SDI without refunding a
        // flick already delivered during this hitstop countdown.
        let geometry = survival.damage_safety.filter(|_| di_stick.is_none() && !tech_owns && mash_stick.is_none());
        survival.sdi.get_or_insert_with(SdiState::default).sample_exclusive_with_previous(
            true,
            context,
            geometry,
            state.delivery.last_mapped_stick.unwrap_or(physical_stick),
        )
    } else {
        survival.sdi = None;
        None
    };
    DamageStickSample { di_stick, sdi_stick, damage_stick: di_stick.or(sdi_stick) }
}

/// Samples the Turbo t-bag and dash-pivot helpers from the physical input.
pub(super) fn sample_turbo_and_pivot(
    state: &mut State,
    frame: &OverlayFrame,
    gate: &PollGate,
) -> (Option<[f32; 2]>, Option<[f32; 2]>) {
    let OverlayFrame { config, physical, physical_stick, physical_right_stick, .. } = *frame;
    let PollGate { policy_buttons, fresh, manual_scope, .. } = *gate;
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
    let turbo_held = policy_buttons & TURBO_TRIGGER != 0
        && !state.delivery.action_owner.physical_inputs().movement_override(policy_buttons);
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
            && physical_right_stick.iter().all(|v| v.is_finite() && v.abs() <= 0.1)
    });
    if pivot_context.is_none() {
        state.combat.dash_pivot = None;
    }
    let pivot_stick = pivot_context.and_then(|context| {
        state
            .combat
            .dash_pivot
            .get_or_insert_with(Default::default)
            .sample(tick, context.status, context.situation, context.stopped, physical_stick)
            .stick
    });
    (turbo_stick, pivot_stick)
}

/// Samples every manual tool for this poll: turbo, dash pivot, posture and damage sticks.
pub(super) fn sample_tools(state: &mut State, frame: &OverlayFrame, gate: &PollGate) -> ToolSamples {
    let OverlayFrame { config, physical_stick, .. } = *frame;
    let PollGate { fresh, manual_scope, mash_stick, .. } = *gate;
    if fresh && manual_scope {
        state.combat.spacing.steer(physical_stick[0]);
    }
    let mut movement_gate = *gate;
    movement_gate.manual_scope &= state.presentation.settings_menu.as_ref()
        .and_then(|menu| menu.for_fighter(state.session_route.fighter_kind?))
        .is_some_and(|menu| menu.manual_assist());
    let (turbo_stick, pivot_stick) = sample_turbo_and_pivot(state, frame, &movement_gate);
    let manual_context = state.combat.manual_context;
    let posture = sample_mapper_posture(state, frame, &movement_gate, manual_context);
    let damage = sample_damage_sticks(state, config, manual_scope, fresh, mash_stick, physical_stick);
    ToolSamples { turbo_stick, pivot_stick, manual_context, posture, damage }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kirby_assist_core::assistance::survival::{auto_di::BlastZone, combat_assist::SdiContext};

    #[test]
    fn temporary_safety_takeover_cannot_refund_an_sdi_flick() {
        let mut state = State::new();
        state.session_route.observed_object = Some(7);
        let config = Config { auto_sdi: true, ..Config::default() };
        let zone = BlastZone { left: -100., right: 100., bottom: -100., top: 100. };
        state.survival.damage_safety = Some(([0.; 2], zone));
        let mut sample = |object, remaining, tech, mash| {
            state.survival.sdi_context = Some(SdiContext {
                object, remaining, damage_stop: true, damage_percent: 10., input_delay: 0., outward: 1.,
            });
            state.survival.tech_output.press = tech;
            sample_damage_sticks(&mut state, &config, true, true, mash, [0.; 2]).sdi_stick
        };
        assert_eq!(sample(8, 12, false, None), None);
        assert_eq!(sample(7, 12, false, None), Some([1., 0.]));
        assert_eq!(sample(7, 11, true, None), None);
        assert_eq!(sample(7, 10, false, Some([-1., 0.])), None);
        assert_eq!(sample(7, 9, false, None), Some([0.; 2]));
        assert_eq!(sample(7, 8, false, None), Some([1., 0.]));
    }
}
