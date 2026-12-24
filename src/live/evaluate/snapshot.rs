//! Shared observation types, publication fences, and policy demand for a single callback.
use super::*;
pub(super) use kirby_assist_core::bridge::facts::*;

/// Freshness fence carried from observation setup through state publication.
pub(super) struct ObservationPublication {
    pub(super) snapshot: kirby_assist_core::shared::observations::observation::SnapshotId,
    /// Session-generation ticket associated with the observation.
    pub(super) session_ticket: SessionTicket,
    /// Controller index associated with the observation.
    pub(super) index: i32,
    /// Input tick associated with the observation.
    pub(super) tick: i64,
    /// Sequence number captured before native reads.
    pub(super) setup_sequence: u64,
}
impl ObservationPublication {
    /// Recheck the publication after native calls, without holding the state lock across them.
    pub(super) fn begin(&self, fighter_kind: i32) -> Option<u64> {
        let object_id = self.snapshot.local;
        let mut state = STATE.try_lock().ok()?;
        if !self.accepts_at(&state, self.setup_sequence) {
            return None;
        }
        if state.session_route.associated_object != Some(object_id)
            || state.session_route.fighter_kind.is_some_and(|kind| kind != fighter_kind)
        {
            return None;
        }
        state.combat.ledge_visits.set_owner(object_id, fighter_kind);
        state.session_route.fighter_kind = Some(fighter_kind);
        state.presentation.menu_fighter_kind = Some(fighter_kind);
        if state.delivery.evaluated_tick == Some(self.tick)
            && state.session_route.observed_object == Some(object_id)
        {
            return None;
        }
        state.session_route.observation_sequence = state.session_route.observation_sequence.wrapping_add(1);
        Some(state.session_route.observation_sequence)
    }

    /// Validates the session plus observation-sequence fence before publication.
    pub(super) fn accepts_at(&self, state: &State, sequence: u64) -> bool {
        state.session_route.session.accepts(self.session_ticket)
            && state.session_route.mapping_index == Some(self.index)
            && kirby_assist_core::shared::observations::observation::observation_inputs_current(
                sequence,
                state.session_route.observation_sequence,
                self.tick,
                state.delivery.raw_tick,
            )
            && RUNTIME_ENABLED.load(Ordering::Acquire)
    }
}

/// Determines the observation needs based on the current state and configuration.
pub(super) fn observation_needs(state: &State, config: &Config) -> ObservationNeeds {
    let menu = state.presentation.settings_menu.as_ref();
    let trump = &state.combat.trump;
    let ledge = state.combat.ledge.policy();
    let trump_held = menu.is_some_and(|menu| menu.ledge_trump_held());
    let file_ledge_timeline = ledge.is_some_and(LedgeTrap::file_timeline_active);

    ObservationNeeds {
        find_trump_edge: trump.needs_edge(trump_held),
        observe_ledge: config.assist.enabled && state.combat.ledge_active,
        continue_ledge_response: ledge.is_some_and(LedgeTrap::needs_response_observation),
        literal_ledge_timeline: ledge.is_some_and(LedgeTrap::file_inputs_only),
        file_ledge_timeline,
        ground_ledge_timeline: ledge.is_some_and(LedgeTrap::file_needs_ground),
        observe_trump: trump_held || trump.active(),
        observe_spacing: state.spacing_allowed(),
        observe_guard: menu.is_some_and(|menu| menu.auto_shield_active()),
    }
}

/// Copy configuration and policy under one lock so contention cannot mimic disabled modes.
pub(super) fn resolve_observation_setup(
    index: i32,
    snapshot: kirby_assist_core::shared::observations::observation::SnapshotId,
    fighter_kind: i32,
    native_status: i32,
    config: Config,
) -> Option<(Config, ObservationPublication, ObservationNeeds, ObservationPolicySnapshot)> {
    let state = STATE.try_lock().ok()?;
    let route = &state.session_route;
    let tick = state.delivery.raw_tick;
    if route.current_human(index, Instant::now(), SESSION_OBSERVATION_GAP) != Some(snapshot.local)
        || route.fighter_kind.is_some_and(|kind| kind != fighter_kind)
        || (state.delivery.evaluated_tick == Some(tick) && route.observed_object == Some(snapshot.local))
    {
        return None;
    }
    let publication = ObservationPublication {
        snapshot, index, tick, session_ticket: route.session.ticket()?, setup_sequence: route.observation_sequence,
    };
    let assist = state
        .presentation
        .settings_menu
        .as_ref()
        .map(|menu| menu.settings(Some(fighter_kind), &config.assist))
        .unwrap_or_else(|| settings_for_fighter(Some(fighter_kind), config.assist));
    let mut config = Config { assist, ..config };
    if let Some(menu) = state.presentation.settings_menu.as_ref() {
        let [di, sdi] = menu.damage_sticks(fighter_kind, [config.auto_di.enabled, config.auto_sdi]);
        config.auto_di.enabled = di;
        config.auto_sdi = sdi;
    }
    let needs = observation_needs(&state, &config);
    let policy = snapshot_observation_policy(&state, fighter_kind, native_status, &config);
    Some((config, publication, needs, policy))
}

fn snapshot_observation_policy(
    state: &State,
    fighter_kind: i32,
    native_status: i32,
    config: &Config,
) -> ObservationPolicySnapshot {
    let menu = state
        .presentation
        .settings_menu
        .as_ref()
        .and_then(|menu| menu.for_fighter(fighter_kind));
    let reflect_config = menu.and_then(|m| m.reflect_config(fighter_kind))
        .and_then(|reflect| reflect.with_input_delay(config.sequence_input_delay_frames));
    let counter_config = menu.and_then(|menu| menu.counter_config(fighter_kind)).map(|mut counter| {
        counter.input_delay = f32::from(config.sequence_input_delay_frames);
        counter
    });
    let analysis_settings = menu.map_or(Default::default(), |menu| menu.fighter_tuning(fighter_kind));
    let modes = state.held_modes();
    let spacing_held = menu.is_some_and(|menu| menu.auto_spacing_held());
    // Ordinary helpers yield to playback. Keep priority observations
    // alive for this fighter so the controller can rank actual events.
    let current = state.session_route.fighter_kind == Some(fighter_kind);
    let counter_held = current && modes.counter_watch;
    let automatic_suspended = !current || modes.automatic_suspended;
    let followups_blocked = state.delivery.action_owner.rules().blocks_new_offense();
    let reactions = menu.filter(|_| current);
    let rules = reactions.and_then(|menu| menu.rule_config());
    let dodge_enabled = reactions.is_some_and(|menu| menu.grab_dodge_enabled());
    let grabs_enabled = reactions.is_some_and(|menu| menu.out_of_shield_enabled());
    use kirby_assist_core::assistance::reaction_rules::AutomaticEvent;
    let event_mask = AutomaticEvent::enabled_mask(
        rules.is_some(),
        grabs_enabled,
        dodge_enabled,
    );
    let cached_rules = reactions.and_then(|menu| menu.automatic_rules());
    let ground_watch = cached_rules.and_then(|rules| rules.automatic_ground_watch(event_mask));
    let want_up_special = cached_rules.is_some_and(|rules| rules.automatic_needs_up_special(event_mask));
    let ordinary_backup = grabs_enabled
        && cached_rules.is_some_and(|rules| {
            rules
                .automatic_sequence(AutomaticEvent::ShieldBackup)
                .is_some()
                && !rules.automatic_needs_up_special(
                    1 << AutomaticEvent::ShieldBackup.index(),
                )
        });
    let engine = state.combat.reactions.policy().filter(|_| rules.is_some());
    let dodge = state.survival.spot_dodge.policy().filter(|_| dodge_enabled);
    let oos = state.survival.oos.policy();
    let oos_target = if grabs_enabled { oos.target() } else { None };
    let rule_target = engine.and_then(|e| e.target());
    let dodge_follow = dodge.and_then(|d| d.follow_target());
    let automatic_sequence_committed = engine.is_some_and(|e| e.committed())
        || grabs_enabled && oos.configured_committed() && !oos.grab_delivery_pending()
        || dodge.is_some_and(|d| d.punish_pending() && !d.grab_delivery_pending());
    let up_b_receipt = grabs_enabled && oos.up_b_receipt_pending()
        || engine.is_some_and(|e| e.up_b_receipt_pending())
        || dodge.is_some_and(|d| d.up_b_receipt_pending());
    let rules_ground = ground_watch.map(|(distance, height)| {
        (
            distance,
            height,
            state.combat.reactions.policy().is_some_and(|engine| engine.needs_ground())
                || state.survival.oos.policy().needs_ground()
                || state.survival.spot_dodge.policy().is_some_and(|dodge| dodge.needs_ground()),
        )
    });

    ObservationPolicySnapshot {
        automatic_suspended,
        guard_clock_source: state.survival.guard.policy().and_then(|hold| hold.clock_source()),
        grab_handoff_pending: state.combat.grab_handoff.pending(),
        grab_handoff_target: state.combat.grab_handoff.target(),
        trip_queued: current && (!followups_blocked || state.delivery.action_owner.protected(Owner::Trip))
            && state.combat.kirby.watching_trip(),
        grab_dodge_enabled: dodge_enabled,
        posture_modes: if !automatic_suspended {
            let (crouch, tilts) = menu
                .map_or_else(Default::default, |menu| menu.posture_modes());
            (crouch, tilts.any())
        } else {
            (false, false)
        },
        counter_config,
        counter_held,
        spacing_held,
        spacing_allowed: current && state.spacing_allowed(),
        oos_enabled: grabs_enabled,
        oos_target,
        reaction_target: state.delivery.action_owner.reaction_target(rule_target, oos_target, dodge_follow),
        rules_on: rules.is_some(),
        rule_target,
        dodge_follow,
        automatic_sequence_committed,
        up_b_receipt,
        rules_ground,
        simple_starts: rules.map_or([None; 3], |rules| rules.simple_starts()),
        dodge_lookahead: kirby_assist_core::assistance::spot_dodge::delivery_lookahead(
            analysis_settings.dodge_lookahead(),
            config.sequence_input_delay_frames,
        ),
        manual_input_epoch: state.delivery.action_owner.physical_inputs().epoch(),
        analysis_settings,
        automatic_limits: menu.map_or([None; 3], |menu| menu.automatic_limits()),
        dodge_direct_up_b: menu
            .and_then(|menu| menu.grab_dodge_sequence())
            .is_none_or(kirby_assist_core::assistance::reaction_rules::starts_direct_up_b),
        want_up_special,
        ordinary_backup,
        floor_history: state.survival.floor_history,
        auto_tech_enabled: menu.map_or(config.controls.auto_tech, |m| m.auto_tech(config.controls.auto_tech)),
        fair_pending: current && (!followups_blocked || state.delivery.action_owner.protected(Owner::Fair))
            && state.combat.kirby.fair_pending(),
        damage_geometry: state.survival.damage_geometry,
        reflect_config,
        reflect_targets: reflect_config.map(|_| state.combat.reflector.policy().targets()),
        reflect_allowed: !automatic_suspended && state.delivery.action_owner.allows(Owner::Reflect),
        counter_allowed: counter_held && state.delivery.action_owner.allows(Owner::Counter),
        counter_aim_target: if counter_held && analysis_settings
            .get(kirby_assist_core::config::fighter::COUNTER_AIM_AFTER_ACTIVATION) == 1.
        {
            state.combat.counter.policy().aim_target()
        } else {
            None
        },
        self_shielded: state.delivery.action_owner.policy_inputs().shield_held()
            || kirby_assist_core::assistance::out_of_shield::shielding(native_status),
    }
}

#[cfg(test)]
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
    let NativeFighterPose { status: native_status, situation, stopped, .. } = own.native;
    let ObservationPolicySnapshot {
        automatic_suspended,
        trip_queued,
        grab_dodge_enabled,
        oos_enabled,
        rules_on,
        dodge_follow,
        automatic_sequence_committed,
        up_b_receipt,
        analysis_settings,
        automatic_limits,
        ..
    } = *policy;
    // Both acquisition and receipt tracking use the same scope. A held
    // mode may suspend ordinary helpers while a response remains enabled.
    let watch_responses = rules_on || oos_enabled || grab_dodge_enabled;
    // The baseline includes both capture links even with reaction rules off.
    // Other policies need the same safety gate independently of those rules.
    let capture_link = reads.capture_link(object);
    let automatic_scope = kirby_assist_core::assistance::reaction_rules::AutomaticObservationScope::new(
        !watch_responses,
        native_status,
        situation,
        stopped,
        capture_link,
        dodge_follow.is_some(),
        automatic_sequence_committed,
    )
    .with_up_b_receipt(
        !watch_responses,
        capture_link,
        up_b_receipt,
        native_status,
        situation,
        dodge_follow.is_some(),
    );
    let trip_kirby =
        kirby_followups::trip_enabled(
            automatic_suspended && !trip_queued,
            analysis_settings.get(kirby_assist_core::config::fighter::TRIP_FOLLOWUP) == 1.,
            fighter_kind,
        );
    let fallback_grab_range = if oos_enabled && automatic_limits[1].is_none() {
        let standing = if config.assist.fighter_kind == fighter_kind {
            config.assist.fighter.grab.standing_range
        } else {
            0.
        };
        analysis_settings.live_auto_grab_range(fighter_kind, standing, reads.scale(object))
    } else {
        0.
    };
    let trip_watch = kirby_followups::trip_watch(trip_kirby, native_status, trip_queued);
    AutomaticFlags {
        capture_link,
        scope: automatic_scope,
        trip_kirby,
        trip_watch,
        fallback_grab_range,
    }
}
