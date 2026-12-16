//! Copied policy settings and demand flags resolved before feature collection.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct ObservationNeeds {
    /// Whether to inspect a new ledge-trump edge.
    pub(super) find_trump_edge: bool,
    /// Whether to inspect a new ledge-trap edge.
    /// Whether general ledge tracking is needed.
    pub(super) observe_ledge: bool,
    /// Whether a preview must initialize its target.
    pub(super) preview_start: bool,
    /// Whether an active ledge response needs another observation.
    pub(super) continue_ledge_response: bool,
    /// Whether a literal sequence's ledge timeline needs observation.
    pub(super) literal_ledge_timeline: bool,
    /// Whether a file sequence's ledge timeline needs observation.
    pub(super) file_ledge_timeline: bool,
    /// Whether ground-specific ledge timeline facts are needed.
    pub(super) ground_ledge_timeline: bool,
    /// Whether to observe the ledge-trump helper.
    pub(super) observe_trump: bool,
    pub(super) observe_spacing: bool,
    pub(super) observe_guard: bool,
}
/// Captures a snapshot of the observation policy for the current state.
/// Copied policy decisions and thresholds shared with one observation pass.
#[derive(Clone, Copy, Default)]
pub(super) struct ObservationPolicySnapshot {
    /// Whether automatic policy actions are currently suspended.
    pub(super) automatic_suspended: bool,
    /// Counter settings captured once for this observation.
    pub(super) counter_config: Option<kirby_assist_core::fighters::auto_counter::Config>,
    /// Whether this fighter has an enabled melee counter.
    pub(super) counter_enabled: bool,
    /// Physical spacing hold captured before native queries.
    pub(super) spacing_held: bool,
    pub(super) counter_held: bool,
    /// Whether a trip follow-up is queued.
    pub(super) trip_queued: bool,
    /// Whether grab dodge is enabled.
    pub(super) grab_dodge_enabled: bool,
    /// Idle-crouch and tilt-turn mode switches.
    pub(super) posture_modes: (bool, bool),
    /// Whether roster data was unavailable for this pass.
    pub(super) roster_missing: bool,
    /// Whether out-of-shield assistance is enabled.
    pub(super) oos_enabled: bool,
    /// Target id currently held by out-of-shield assistance.
    pub(super) oos_target: Option<u32>,
    /// Whether reaction rules are enabled.
    pub(super) rules_on: bool,
    /// Target id currently locked by a reaction rule.
    pub(super) rule_target: Option<u32>,
    /// Target retained for a dodge follow-up.
    pub(super) dodge_follow: Option<u32>,
    /// Whether an automatic sequence currently owns the action reservation.
    pub(super) automatic_sequence_committed: bool,
    /// Whether an up-special receipt is pending confirmation.
    pub(super) up_b_receipt: bool,
    /// Ground-rule distance, height, and active settings.
    pub(super) rules_ground: Option<(f32, f32, bool)>,
    /// Simple-rule start conditions for the three rule slots.
    pub(super) simple_starts: [Option<kirby_assist_core::policies::reaction_rules::SimpleStart>; 3],
    /// Configured dodge lookahead in frames.
    pub(super) dodge_lookahead: f32,
    /// Input epoch used to correlate observation with physical input.
    pub(super) manual_input_epoch: u64,
    /// Fighter-specific tuning used for analysis.
    pub(super) analysis_settings: kirby_assist_core::fighters::fighter_tuning::Tuning,
    /// Time/distance limits for the three automatic sequences.
    pub(super) automatic_limits: [Option<(f32, f32)>; 3],
    /// Whether dodge rules can directly issue up-special.
    pub(super) dodge_direct_up_b: bool,
    /// Whether any enabled policy requests an up-special observation.
    pub(super) want_up_special: bool,
    /// Whether ordinary backup rules are available.
    pub(super) ordinary_backup: bool,
    /// Whether native policy inputs indicate shielding.
    pub(super) self_shielded: bool,
    pub(super) damage_geometry: Option<damage::GeometryCache>,
    pub(super) reflect_config: Option<kirby_assist_core::fighters::game_and_watch::Config>,
    pub(super) reflect_target: Option<kirby_assist_core::fighters::game_and_watch::ProjectileKey>,
    pub(super) reflect_allowed: bool,
    pub(super) counter_allowed: bool,
    pub(super) counter_aim_target: Option<u32>,
    pub(super) guard_clock_source: Option<u32>,
    pub(super) auto_tech_enabled: bool,
    pub(super) fair_pending: bool,
}

/// Determines the observation needs based on the current state and configuration.
pub(super) fn observation_needs(state: &State, config: &Config) -> ObservationNeeds {
    let trump_held = state
        .presentation
        .settings_menu
        .as_ref()
        .is_some_and(|menu| menu.ledge_trump_held());
    let preview_selected = state
        .presentation
        .settings_menu
        .as_ref()
        .is_some_and(|m| m.preview_slot().is_some());
    let file_ledge_timeline = state
        .combat
        .ledge
        .policy()
        .is_some_and(LedgeTrap::file_timeline_active);

    ObservationNeeds {
        find_trump_edge: state
            .combat
            .trump
            .as_ref()
            .is_none_or(|trump| trump.needs_edge(trump_held))
            && state
                .combat
                .trump_seek_tick
                .is_none_or(|last| state.delivery.raw_tick.wrapping_sub(last) >= 30)
            && trump_held,
        observe_ledge: config.assist.enabled && state.combat.ledge_active,
        preview_start: preview_selected && !file_ledge_timeline,
        continue_ledge_response: state
            .combat
            .ledge
            .policy()
            .is_some_and(LedgeTrap::needs_response_observation),
        literal_ledge_timeline: state
            .combat
            .ledge
            .policy()
            .is_some_and(LedgeTrap::file_inputs_only),
        file_ledge_timeline,
        ground_ledge_timeline: state
            .combat
            .ledge
            .policy()
            .is_some_and(LedgeTrap::file_needs_ground),
        observe_trump: trump_held || state.combat.trump.as_ref().is_some_and(LedgeTrump::active),
        observe_spacing: state
            .presentation
            .settings_menu
            .as_ref()
            .is_some_and(|m| m.auto_spacing_held()),
        observe_guard: state.presentation.settings_menu.as_ref().is_some_and(|m| {
            m.auto_shield_active(state.combat.ledge_active, config.autopilot_shield)
        }),
    }
}

/// Resolves the observation setup for the given fighter and session,
pub(super) fn resolve_observation_setup(
    index: i32,
    session_ticket: SessionTicket,
    fighter_kind: i32,
    config: Config,
) -> Option<(Config, u64, ObservationNeeds)> {
    let (config, setup_sequence, needs) = {
        let state = STATE.try_lock().ok()?;
        if !state.session_route.session.accepts(session_ticket)
            || state.session_route.mapping_index != Some(index)
        {
            return None;
        }
        let assist = state
            .presentation
            .settings_menu
            .as_ref()
            .map(|menu| menu.settings(Some(fighter_kind), &config.assist))
            .unwrap_or_else(|| settings_for_fighter(Some(fighter_kind), config.assist));
        let mut config = Config { assist, ..config };
        if let Some(menu) = state.presentation.settings_menu.as_ref() {
            let [di, sdi] =
                menu.damage_sticks(fighter_kind, [config.auto_di.enabled, config.auto_sdi]);
            config.auto_di.enabled = di;
            config.auto_sdi = sdi;
        }
        let needs = observation_needs(&state, &config);
        (config, state.session_route.observation_sequence, needs)
    };
    Some((config, setup_sequence, needs))
}
/// Captures a snapshot of the observation policy for the given fighter, configuration, and context.
pub(super) fn snapshot_observation_policy(
    fighter_kind: i32,
    native_status: i32,
    config: &Config,
) -> ObservationPolicySnapshot {
    STATE
        .try_lock()
        .ok()
        .map_or_else(ObservationPolicySnapshot::default, |state| {
            let menu = state
                .presentation
                .settings_menu
                .as_ref()
                .and_then(|menu| menu.for_fighter(fighter_kind));
            let counter_config = menu.and_then(|menu| menu.counter_config(fighter_kind))
                .map(|mut counter| {
                    counter.input_delay = f32::from(config.sequence_input_delay_frames);
                    counter
                });
            let spacing_held = menu.is_some_and(|menu| menu.auto_spacing_held());
            let counter_held = menu.is_some_and(|menu| menu.counter_held());
            let ledge_acquired = state.combat.ledge_active
                && state.combat.ledge.policy().is_some_and(LedgeTrap::committed_input_pending);
            let counter_acquired = counter_held && (state.combat.counter.policy().active()
                || state.combat.counter.output().owned != 0);
            let automatic_suspended = state.session_route.fighter_kind != Some(fighter_kind)
                || ledge_acquired || counter_acquired
                || menu.is_some_and(|menu| menu.reserves_automatic_modes());
            let reaction_watch = state.session_route.fighter_kind == Some(fighter_kind)
                && !counter_acquired;
            let rules = reaction_watch
                .then(|| menu.and_then(|menu| menu.rule_config()))
                .flatten();
            let dodge_enabled = menu.is_some_and(|menu| menu.grab_dodge_enabled())
                && (!automatic_suspended
                    || (spacing_held || counter_held)
                        && state.session_route.fighter_kind == Some(fighter_kind)
                        && !state.combat.ledge_active);
            let spacing_defense = spacing_held
                && state.session_route.fighter_kind == Some(fighter_kind)
                && !state.combat.ledge_active;
            let grabs_enabled = (spacing_defense || !automatic_suspended)
                && menu.is_some_and(|menu| menu.out_of_shield_enabled());
            let event_mask = kirby_assist_core::policies::reaction_rules::AutomaticEvent::enabled_mask(
                rules.is_some(),
                grabs_enabled,
                dodge_enabled,
            );
            let cached_rules = reaction_watch
                .then(|| menu.and_then(|menu| menu.automatic_rules()))
                .flatten();
            let ground_watch =
                cached_rules.and_then(|rules| rules.automatic_ground_watch(event_mask));
            let want_up_special =
                cached_rules.is_some_and(|rules| rules.automatic_needs_up_special(event_mask));
            let ordinary_backup = grabs_enabled
                && cached_rules.is_some_and(|rules| {
                    rules
                        .automatic_sequence(
                            kirby_assist_core::policies::reaction_rules::AutomaticEvent::ShieldBackup,
                        )
                        .is_some()
                        && !rules.automatic_needs_up_special(
                            1 << kirby_assist_core::policies::reaction_rules::AutomaticEvent::ShieldBackup
                                .index(),
                        )
                });
            let continuing_reaction = spacing_held
                && state.delivery.action_owner.current_owner() == Some(Owner::RollRead)
                && !state.combat.ledge_active && !counter_held;
            let (rule_target, dodge_follow, automatic_sequence_committed, up_b_receipt) =
                if automatic_suspended && !continuing_reaction {
                    (
                        None,
                        if dodge_enabled {
                            state
                                .survival
                                .spot_dodge
                                .policy()
                                .and_then(|dodge| dodge.target())
                        } else {
                            None
                        },
                        false,
                        false,
                    )
                } else {
                    (
                        state
                            .combat
                            .reactions
                            .policy()
                            .and_then(|engine| engine.target()),
                        state
                            .survival
                            .spot_dodge
                            .policy()
                            .and_then(|dodge| dodge.follow_target()),
                        state
                            .combat
                            .reactions
                            .policy()
                            .is_some_and(|engine| engine.committed())
                            || state.survival.oos.policy().configured_committed()
                                && !state.survival.oos.policy().grab_delivery_pending()
                            || state.survival.spot_dodge.policy().is_some_and(|dodge| {
                                dodge.punish_pending() && !dodge.grab_delivery_pending()
                            }),
                        state.survival.oos.policy().up_b_receipt_pending()
                            || state
                                .combat
                                .reactions
                                .policy()
                                .is_some_and(|engine| engine.up_b_receipt_pending())
                            || state
                                .survival
                                .spot_dodge
                                .policy()
                                .is_some_and(|dodge| dodge.up_b_receipt_pending()),
                    )
                };
            let rules_ground = ground_watch.map(|(distance, height)| {
                (
                    distance,
                    height,
                    state
                        .combat
                        .reactions
                        .policy()
                        .is_some_and(|engine| engine.needs_ground())
                        || state.survival.oos.policy().needs_ground()
                        || state
                            .survival
                            .spot_dodge
                            .policy()
                            .is_some_and(|dodge| dodge.needs_ground()),
                )
            });

            ObservationPolicySnapshot {
                automatic_suspended,
                guard_clock_source: state.survival.guard_hold.as_ref().and_then(|hold| hold.clock_source()),
                trip_queued: !automatic_suspended
                    && kirby_followups::watching(&state.combat.trip_followup),
                grab_dodge_enabled: dodge_enabled,
                posture_modes: if !automatic_suspended {
                    let (crouch, menu_turn) =
                        menu.map_or((false, false), |menu| menu.posture_modes());
                    (
                        crouch,
                        menu_turn || config.auto_turn_tilts_active && config.auto_turn_tilts.any()
                            && menu.is_none_or(|m| m.tilt_assist_enabled()),
                    )
                } else {
                    (false, false)
                },
                roster_missing: state
                    .session_route
                    .ledge_roster
                    .is_none_or(|(_, observed_tick)| observed_tick != state.delivery.raw_tick),
                counter_config,
                counter_enabled: counter_config.is_some() && counter_held,
                counter_held,
                spacing_held,
                oos_enabled: grabs_enabled,
                oos_target: if automatic_suspended && !spacing_defense {
                    None
                } else {
                    state.survival.oos.policy().target()
                },
                rules_on: rules.is_some(),
                rule_target,
                dodge_follow,
                automatic_sequence_committed,
                up_b_receipt,
                rules_ground,
                simple_starts: rules.map_or([None; 3], |rules| rules.simple_starts()),
                dodge_lookahead: menu.map_or(kirby_assist_core::policies::spot_dodge::LOOKAHEAD, |menu| {
                    menu.dodge_lookahead()
                }),
                manual_input_epoch: state.delivery.action_owner.physical_inputs().epoch(),
                analysis_settings: menu
                    .map_or(Default::default(), |menu| menu.fighter_tuning(fighter_kind)),
                automatic_limits: menu.map_or([None; 3], |menu| menu.automatic_limits()),
                dodge_direct_up_b: menu
                    .and_then(|menu| menu.grab_dodge_sequence())
                    .is_none_or(kirby_assist_core::policies::reaction_rules::starts_direct_up_b),
                want_up_special,
                ordinary_backup,
                auto_tech_enabled: menu.map_or(config.controls.auto_tech,
                    |m| m.auto_tech(config.controls.auto_tech)),
                fair_pending: !automatic_suspended
                    && kirby_followups::fair_active(&state.combat.fair_followup),
                damage_geometry: state.survival.damage_geometry,
                reflect_config: menu.and_then(|m| m.reflect_config(fighter_kind)),
                reflect_target: state.combat.reflector.policy().target_key(),
                reflect_allowed: !automatic_suspended
                    && state.delivery.action_owner.allows(Owner::Reflect),
                counter_allowed: counter_held && state.delivery.action_owner.allows(Owner::Counter),
                counter_aim_target: menu.filter(|m| m.counter_held()
                    && m.fighter_tuning(fighter_kind)
                        .get(kirby_assist_core::fighters::fighter_tuning::COUNTER_AIM_AFTER_ACTIVATION) == 1.)
                    .and_then(|_| state.combat.counter.policy().aim_target()),
                self_shielded: state.delivery.action_owner.policy_inputs().shield_held()
                    || matches!(
                        native_status,
                        kirby_assist_core::fighters::native_states::GUARD_ON
                            ..=kirby_assist_core::fighters::native_states::GUARD_DAMAGE
                    ),
            }
        })
}
/// Grab reach limits for the automatic modes; saved per-mode limits override tuning.
/// Resolved distance and vertical bounds for automatic grab policies.
#[derive(Clone, Copy)]
pub(super) struct AutoGrabLimits {
    /// Range used when no configured shield-grab recipe supplies one.
    pub(super) fallback_grab_range: f32,
    /// Primary grab target distance.
    pub(super) range: f32,
    /// Maximum vertical difference for shield-based grabs.
    pub(super) shield_height: f32,
    /// Backup grab target distance.
    pub(super) backup_range: f32,
    /// Backup grab maximum vertical difference.
    pub(super) backup_height: f32,
}
/// Automatic-mode scope and follow-up watches derived from the policy snapshot.
/// Resolved observation switches and limits for automatic helpers.
#[derive(Clone, Copy)]
pub(super) struct AutomaticFlags {
    /// Whether a command-grab capture link requires clock observation.
    pub(super) capture_link: bool,
    /// Scope rules governing automatic observations.
    pub(super) scope: kirby_assist_core::policies::reaction_rules::AutomaticObservationScope,
    /// Whether Kirby-specific trip observation is enabled.
    pub(super) trip_kirby: bool,
    /// Whether trip-target watches are active.
    pub(super) trip_watch: bool,
    /// Resolved automatic grab ranges.
    pub(super) limits: AutoGrabLimits,
}
/// Derives the automatic-mode scope, Kirby follow-up watches and grab limits
/// from the policy snapshot and the fighter's own pose.
pub(super) unsafe fn derive_automatic_flags(
    reads: &frame::FrameReads,
    object: *mut game::Object,
    config: &Config,
    fighter_kind: i32,
    own: &NativeObservationBasics,
    policy: &ObservationPolicySnapshot,
) -> AutomaticFlags {
    let NativeObservationBasics { native: NativeFighterPose { status: native_status, situation: native_auto_ground, stopped: native_auto_stopped, .. }, .. } = *own;
    let ObservationPolicySnapshot {
        automatic_suspended,
        trip_queued,
        grab_dodge_enabled,
        oos_enabled,
        oos_target,
        rules_on,
        rule_target,
        dodge_follow,
        automatic_sequence_committed,
        up_b_receipt,
        analysis_settings,
        automatic_limits,
        ..
    } = *policy;
    let own_capture_link = if (!automatic_suspended || grab_dodge_enabled || oos_enabled || rules_on)
        && (rules_on
            || oos_enabled
            || grab_dodge_enabled
            || rule_target.is_some()
            || oos_target.is_some()
            || dodge_follow.is_some())
        && (kirby_assist_core::policies::reaction_rules::automatic_start_status(native_status)
            || grab_dodge_enabled && kirby_assist_core::policies::spot_dodge::ground_status(native_status)
            || automatic_sequence_committed
            || native_status == kirby_assist_core::fighters::native_states::ESCAPE && dodge_follow.is_some())
    {
        reads.capture_link(object)
    } else {
        false
    };
    let automatic_scope = kirby_assist_core::policies::reaction_rules::AutomaticObservationScope::new(
        automatic_suspended && !oos_enabled && !rules_on,
        native_status,
        native_auto_ground,
        native_auto_stopped,
        own_capture_link,
        dodge_follow.is_some(),
        automatic_sequence_committed,
    )
    .with_up_b_receipt(
        automatic_suspended && !automatic_sequence_committed,
        own_capture_link,
        up_b_receipt,
        native_status,
        native_auto_ground,
        dodge_follow.is_some(),
    );
    let trip_kirby = kirby_followups::trip_enabled(
        automatic_suspended,
        config.down_tilt_trip_smash,
        fighter_kind,
    );
    let fallback_grab_range = if oos_enabled && automatic_limits[1].is_none() {
        let standing = if config.assist.fighter_kind == fighter_kind {
            config.assist.fighter.grab.standing_range
        } else {
            0.
        };
        analysis_settings.auto_grab_range(fighter_kind, standing)
    } else {
        0.
    };
    let auto_grab_range = automatic_limits[1].map_or(fallback_grab_range, |v| v.0);
    let auto_shield_height = automatic_limits[1].map_or(24., |v| v.1);
    let auto_backup_range = automatic_limits[2].map_or(auto_grab_range, |v| v.0);
    let auto_backup_height = automatic_limits[2].map_or(24., |v| v.1);
    let trip_watch = kirby_followups::trip_watch(trip_kirby, native_status, trip_queued);
    AutomaticFlags {
        capture_link: own_capture_link,
        scope: automatic_scope,
        trip_kirby,
        trip_watch,
        limits: AutoGrabLimits {
            fallback_grab_range,
            range: auto_grab_range,
            shield_height: auto_shield_height,
            backup_range: auto_backup_range,
            backup_height: auto_backup_height,
        },
    }
}
