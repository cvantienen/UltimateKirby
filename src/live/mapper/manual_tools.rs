//! Physical manual-tool proposals: posture, damage sticks, Turbo, pivot, and ledge walking.
use super::*;

/// Each manual tool's proposal for this poll, before owner arbitration.
#[derive(Clone, Copy)]
pub(super) struct ToolSamples {
    /// Turbo helper's complete controller proposal.
    pub(super) turbo_output: TurboOutput,
    /// Turbo helper's left-stick proposal.
    pub(super) turbo_stick: Option<[f32; 2]>,
    /// Dash-pivot helper's left-stick proposal.
    pub(super) pivot_stick: Option<[f32; 2]>,
    /// Manual ledge-walk helper's left-stick proposal.
    pub(super) manual_walk_stick: Option<[f32; 2]>,
    /// Snapshot of the current native action context.
    pub(super) manual_context: Option<ManualContext>,
    /// Posture helper output and targeting metadata.
    pub(super) posture: PostureSample,
    /// Button mask consumed by the menu.
    pub(super) menu_consumed: u32,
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

/// Represents a sampled posture, including configured C-stick inputs, controller output, and tilt aiming status.
/// Bundles the posture helper's output with any sampled C-stick setup.
#[derive(Clone, Copy)]
pub(super) struct PostureSample {
    /// Optional pair of desired left- and right-stick values for configured posture.
    pub(super) configured_c_stick: Option<([f32; 2], [f32; 2])>,
    /// Posture helper's composed controller output.
    pub(super) output: ControllerOutput,
    /// Whether configured tilt logic is actively targeting a direction.
    pub(super) tilt_aiming: bool,
}

/// Samples configured posture assistance using copied physical and native input state.
pub(super) fn sample_mapper_posture(
    state: &mut State,
    frame: &OverlayFrame,
    gate: &PollGate,
    manual_context: Option<ManualContext>,
) -> PostureSample {
    let OverlayFrame {
        physical,
        physical_stick,
        physical_right_stick,
        ..
    } = *frame;
    let PollGate {
        manual_scope,
        fresh,
        policy_buttons,
        ..
    } = *gate;
    let (idle_crouch, menu_tilt_turn) = state
        .presentation
        .settings_menu
        .as_ref()
        .map_or((false, false), |m| m.posture_modes());
    let configured_turn = frame.config.auto_turn_tilts_active && frame.config.auto_turn_tilts.any();
    let tilt_turn = configured_turn || menu_tilt_turn;
    let tilt_settings = if configured_turn {
        frame.config.auto_turn_tilts
    } else {
        state
            .session_route
            .fighter_kind
            .map_or(Default::default(), |kind| {
                state
                    .presentation
                    .settings_menu
                    .as_ref()
                    .map_or(Default::default(), |menu| {
                        menu.fighter_tuning(kind).tilt_turn(kind)
                    })
            })
    };
    let tilt_turn = tilt_turn
        && manual_context.is_some_and(|context| {
            kirby_assist_core::policies::posture::Posture::physical_tilt_allowed(
                frame.config.auto_turn_tilts_c_stick_tilt_mapping,
                physical,
                physical_right_stick,
                context,
            )
        });
    let posture_target = state.combat.posture_target;
    let posture_floor_safe = state.combat.posture_floor_safe;
    let configured_c_stick = manual_context.and_then(|context| {
        (manual_scope && fresh && tilt_turn)
            .then(|| {
                kirby_assist_core::policies::posture::Posture::configured_c_stick(
                    tilt_settings,
                    policy_buttons,
                    physical_stick,
                    physical_right_stick,
                    posture_target,
                    context,
                )
            })
            .flatten()
    });
    let posture = manual_context.map_or_else(ControllerOutput::default, |context| {
        let tool = state.combat.posture.get_or_insert_with(Default::default);
        tool.sample_configured(
            manual_scope && fresh,
            idle_crouch
                && posture_floor_safe
                // Yield immediately on action edges and release polls.
                && kirby_assist_core::policies::posture::Posture::idle_buttons_clear(physical),
            tilt_turn,
            tilt_settings,
            policy_buttons,
            physical_stick,
            physical_right_stick,
            posture_target,
            context,
        )
    });
    // Turnaround tilt and idle crouch stay passive at the
    // lowest priority, including physical tilt buffer gaps.
    let tilt_aiming = tilt_turn
        && posture.stick.is_some()
        && (configured_c_stick.is_some()
            || kirby_assist_core::policies::posture::Posture::any_tilt_intent(
                policy_buttons,
                physical_stick,
                physical_right_stick,
            ));
    PostureSample {
        configured_c_stick,
        output: posture,
        tilt_aiming,
    }
}
/// Handles manual ledge walking, returning the appropriate stick input if conditions are met.
pub(super) fn manual_ledge_walk(
    state: &State,
    frame: &OverlayFrame,
    gate: &PollGate,
    turbo: TurboOutput,
) -> Option<[f32; 2]> {
    let OverlayFrame {
        config,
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
    if !manual_scope
        || policy_buttons & MAPPER_L == 0
        || !state.combat.ledge_active
        || state
            .presentation
            .settings_menu
            .as_ref()
            .is_some_and(|menu| menu.preview_slot().is_some())
    {
        return None;
    }
    let settings = state.presentation.settings_menu.as_ref().map_or_else(
        || settings_for_fighter(state.session_route.fighter_kind, config.assist),
        |p| p.settings(state.session_route.fighter_kind, &config.assist),
    );
    if !settings.enabled {
        return None;
    }

    let walking = if fresh && settings.manual_spacing && state.combat.ledge_walk_ready {
        let stick = ledge_walk_stick(physical_stick, settings.walk_strength);
        let spot = state.combat.ledge_visits.walking_ledge();
        let manual_attack = policy_buttons
            & (kirby_assist_core::shared::native_input::MAPPER_A
                | kirby_assist_core::shared::native_input::MAPPER_B
                | settings.grab_button)
            != 0
            || physical_right_stick.iter().any(|value| value.abs() > 0.2);
        if manual_attack {
            return None;
        }
        Some(match (state.combat.ledge_walk_motion, spot) {
            (Some((position, velocity)), Some(spot)) => {
                kirby_assist_core::manual_controls::stop_walk_at_ledge(
                    stick,
                    position,
                    velocity,
                    spot,
                    settings.stand_distance,
                )
            }
            _ => stick,
        })
    } else {
        None
    };
    if state.combat.ledge.output().stick.is_none() && turbo.stick.is_none() {
        walking
    } else {
        None
    }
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
                    damage_trajectory
                        .filter(|t| t.valid())
                        .map(|t| (t.position, t.blast)),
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
) -> (TurboOutput, Option<[f32; 2]>) {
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
    let tick = state
        .delivery
        .policy_tick
        .unwrap_or(state.delivery.raw_tick);
    let can_move = fresh && state.delivery.policy_tick.is_some() && state.combat.turbo_ready;
    // The selected button binding alone activates Turbo t-bag.
    // L3 is not remapped to the L ledge-assist role.
    let turbo_held = policy_buttons & TURBO_TRIGGER != 0;
    let turbo_facing = state.combat.manual_context.map_or(1.0, |ctx| ctx.facing);
    let turbo_input_tick = state.delivery.raw_tick;
    let turbo_output = state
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
        );
    // Bound directions are consumed by the menu adapter. Normal
    // directions pass through; no hard-coded B-reverse/trump.
    // L holds ledge trap; held Y runs its saved mode.
    // Changing tools releases the previous policy.
    // Stale observations still release automation ownership.
    let turbo_stick = turbo_output.stick;
    let pivot_context = state.combat.manual_context.filter(|_| {
        fresh
            && manual_scope
            && state.delivery.policy_tick.is_some()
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
    (turbo_output, pivot_stick)
}

/// Samples every manual tool for this poll: turbo, dash pivot, ledge walk, posture and damage sticks.
pub(super) fn sample_tools(
    state: &mut State,
    frame: &OverlayFrame,
    gate: &PollGate,
    prep: &mut MapperPreparation,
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
    let (turbo_output, pivot_stick) = sample_turbo_and_pivot(state, frame, gate);
    let turbo_stick = turbo_output.stick;
    let manual_walk_stick = manual_ledge_walk(state, frame, gate, turbo_output);
    let manual_context = state.combat.manual_context;
    let posture = sample_mapper_posture(state, frame, gate, manual_context);
    // Menu input is reserved during entry/respawn too.
    let menu_consumed = if state.presentation.menu_battle_active
        && state.presentation.menu_fighter_kind.is_some()
    {
        state
            .presentation
            .settings_menu
            .as_ref()
            .map_or(0, |menu| menu.consumed)
    } else {
        0
    };
    prep.reserved_dpad |=
        menu_consumed & kirby_assist_core::shared::native_input::MAPPER_DPAD_BUTTONS;

    let damage = sample_damage_sticks(
        state,
        config,
        manual_scope,
        fresh,
        mash_stick,
        physical_stick,
    );
    ToolSamples {
        turbo_output,
        turbo_stick,
        pivot_stick,
        manual_walk_stick,
        manual_context,
        posture,
        menu_consumed,
        damage,
    }
}
