//! Tech and mash policy sampling from copied native facts.
use super::*;

/// Mash and tech sampling. Returns the policy tick, absent during hitstop.
///
pub(super) fn sample_tech_and_mash(state: &mut State, p: &Pass, _tick: i64) -> Option<i64> {
    if state
        .presentation
        .settings_menu
        .as_ref()
        .is_some_and(|menu| menu.counter_held())
    {
        state.survival.tech_input = None;
        state.survival.tech_output = Default::default();
        state.delivery.policy = None;
        state.delivery.policy_tick = None;
        state.delivery.mash_stick = None;
        return None;
    }
    let Pass {
        config,
        object_id,
        own:
            NativeObservationBasics {
                stopped,
                motion_frame: ledge_motion_frame,
                motion_kind: own_motion_kind,
                ..
            },
        tech_obs:
            TechObservation {
                clatter_remaining,
                clatter,
                auto_tech_enabled,
                assessment,
                native_guard,
                reaction_remaining,
                tech,
                ..
            },
        ..
    } = *p;
    // Tech needs the last GAME-visible ZR to decide whether a release is
    // required. The restored physical trace may differ from that last output.
    let previous_buttons = if state.delivery.last_output_buttons
        & config.control_layout.physical_buttons(MAPPER_ZR)
        != 0
    {
        HID_ZR
    } else {
        0
    };

    // During hitstop, publish neutral mash input. Tech retains native delivery
    // receipts and advances cooldown only from native reaction/motion progress.
    let policy_tick = state
        .delivery
        .animation_clock
        .get_or_insert_with(AnimationClock::default)
        .observe(
            AnimationSample {
                object: object_id,
                status: assessment.status,
                kind: own_motion_kind,
                frame: ledge_motion_frame,
                auxiliary: if clatter { clatter_remaining } else { 0.0 },
            },
            stopped,
        );
    state.delivery.policy_tick = policy_tick;
    if policy_tick.is_none() {
        if let Some(policy) = state.delivery.policy.as_mut() {
            policy.pause_inputs();
        }
    }
    let auto_mash = state
        .presentation
        .settings_menu
        .as_ref()
        .map_or(config.controls.auto_mash, |menu| {
            menu.auto_mash(config.controls.auto_mash)
        });
    if let Some(policy_tick) = policy_tick {
        state
            .delivery
            .policy
            .get_or_insert_with(RawAutoControls::default)
            .update_with_buttons(
                kirby_assist_core::live_input::LiveSettings {
                    auto_tech: false,
                    auto_mash,
                    ..config.controls
                },
                policy_tick,
                object_id,
                clatter,
                false,
                previous_buttons,
            )
    } else {
        0
    };
    let guard_held = state.delivery.last_mapped_guard;
    let prepare_guard = !clatter && tech;
    state.survival.tech_output = state
        .survival
        .tech_input
        .get_or_insert_with(TechInput::default)
        .sample_with_native_delivery(
            config.controls.enabled && auto_tech_enabled,
            config.controls.takeover,
            config.controls.tech_cooldown,
            TechContext {
                object: object_id,
                status: assessment.status,
                motion: own_motion_kind,
                frame: ledge_motion_frame,
                rate: p.own.motion_rate,
                stopped,
                remaining_stop: assessment.remaining_stop,
                contact_in: if prepare_guard {
                    assessment.contact_in
                } else {
                    None
                },
                input_delay: tech::TECH_INPUT_DELAY_FRAMES,
                previous_guard: guard_held,
                prepare_guard,
            },
            reaction_remaining,
            kirby_assist_core::shared::survival::tech_input::DEFAULT_PASSIVE_TRIGGER_FRAME,
            kirby_assist_core::shared::survival::tech_input::DEFAULT_GANON_PASSIVE_TRIGGER_FRAME,
            native_guard,
        );

    policy_tick
}
