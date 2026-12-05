//! Technical: Collects live fighter observations and coordinates read-only
//! native facts with portable policy state.
//! Plain English: This module watches the active fighter and passes copied
//! information to the assistance logic.
use super::*;

/// Reentrancy guard for full fighter observations.
static OBSERVING_FIGHTER: AtomicBool = AtomicBool::new(false);

// Native queries can re-enter command hooks. Never recursively sample another
// full observation while the mapper's synchronous refresh is in progress.
/// RAII lease that clears the observation guard when a callback exits.
struct FighterObservationGuard;
impl FighterObservationGuard {
    /// Acquires the guard with compare-exchange or returns `None` if occupied.
    fn acquire() -> Option<Self> {
        OBSERVING_FIGHTER
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .ok()
            .map(|_| Self)
    }
}
impl Drop for FighterObservationGuard {
    /// Releases the reentrancy flag with release ordering.
    fn drop(&mut self) {
        OBSERVING_FIGHTER.store(false, Ordering::Release);
    }
}
#[derive(Clone, Copy)]
struct ObservationNeeds {
    /// Whether to inspect a new ledge-trump edge.
    find_trump_edge: bool,
    /// Whether to inspect a new ledge-trap edge.
    find_trap_edge: bool,
    /// Whether general ledge tracking is needed.
    observe_ledge: bool,
    /// Whether a preview must initialize its target.
    preview_start: bool,
    /// Whether an active ledge response needs another observation.
    continue_ledge_response: bool,
    /// Whether a literal sequence's ledge timeline needs observation.
    literal_ledge_timeline: bool,
    /// Whether a file sequence's ledge timeline needs observation.
    file_ledge_timeline: bool,
    /// Whether ground-specific ledge timeline facts are needed.
    ground_ledge_timeline: bool,
    /// Whether to observe the ledge-trump helper.
    observe_trump: bool,
    observe_spacing: bool,
    observe_guard: bool,
}
/// Captures a snapshot of the observation policy for the current state.
/// Copied policy decisions and thresholds shared with one observation pass.
#[derive(Clone, Copy, Default)]
struct ObservationPolicySnapshot {
    /// Whether automatic policy actions are currently suspended.
    automatic_suspended: bool,
    /// Counter settings captured once for this observation.
    counter_config: Option<kirby_assist_core::auto_counter::Config>,
    /// Whether this fighter has an enabled melee counter.
    counter_enabled: bool,
    /// Physical spacing hold captured before native queries.
    spacing_held: bool,
    counter_held: bool,
    /// Whether a trip follow-up is queued.
    trip_queued: bool,
    /// Whether grab dodge is enabled.
    grab_dodge_enabled: bool,
    /// Idle-crouch and tilt-turn mode switches.
    posture_modes: (bool, bool),
    /// Whether roster data was unavailable for this pass.
    roster_missing: bool,
    /// Whether out-of-shield assistance is enabled.
    oos_enabled: bool,
    /// Target id currently held by out-of-shield assistance.
    oos_target: Option<u32>,
    /// Whether reaction rules are enabled.
    rules_on: bool,
    /// Target id currently locked by a reaction rule.
    rule_target: Option<u32>,
    /// Target retained for a dodge follow-up.
    dodge_follow: Option<u32>,
    /// Whether an automatic sequence currently owns the action reservation.
    automatic_sequence_committed: bool,
    /// Whether an up-special receipt is pending confirmation.
    up_b_receipt: bool,
    /// Ground-rule distance, height, and active settings.
    rules_ground: Option<(f32, f32, bool)>,
    /// Simple-rule start conditions for the three rule slots.
    simple_starts: [Option<kirby_assist_core::reaction_rules::SimpleStart>; 3],
    /// Configured dodge lookahead in frames.
    dodge_lookahead: f32,
    /// Input epoch used to correlate observation with physical input.
    manual_input_epoch: u64,
    /// Fighter-specific tuning used for analysis.
    analysis_settings: kirby_assist_core::fighter_tuning::Tuning,
    /// Time/distance limits for the three automatic sequences.
    automatic_limits: [Option<(f32, f32)>; 3],
    /// Whether dodge rules can directly issue up-special.
    dodge_direct_up_b: bool,
    /// Whether any enabled policy requests an up-special observation.
    want_up_special: bool,
    /// Whether ordinary backup rules are available.
    ordinary_backup: bool,
    /// Whether native policy inputs indicate shielding.
    self_shielded: bool,
}

/// Tests locked and nearby targets against the configured ground-rule watch range.
fn rule_needs_ground_observation(
    ground_watch: Option<(f32, f32, bool)>,
    target_is_locked: bool,
    targets: &[Option<kirby_assist_core::roll_read::Target>; 8],
    position: [f32; 2],
    follow_requested: bool,
    follow: Option<&kirby_assist_core::gameplay::Opponent>,
) -> bool {
    let Some((distance, height, active)) = ground_watch else {
        return false;
    };
    if target_is_locked {
        return active;
    }

    let limits = [distance, height];
    targets.iter().flatten().any(|target| {
        (matches!(
            target.status,
            kirby_assist_core::native_states::ESCAPE
                ..=kirby_assist_core::native_states::ESCAPE_AIR_SLIDE
        ) || target.vulnerable_in == Some(0.))
            && observations::within_observation_range(position, target.position, limits)
    }) || follow_requested
        && follow.is_some_and(|enemy| {
            observations::within_observation_range(position, enemy.position, limits)
        })
}

/// Determines the observation needs based on the current state and configuration.
fn observation_needs(state: &State, config: &Config) -> ObservationNeeds {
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
        .as_ref()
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
        find_trap_edge: config.assist.enabled
            && config.assist.auto_position
            && !config.assist.manual_spacing
            && !config.assist.distance_agnostic
            && state.combat.ledge_active
            && !preview_selected
            && state
                .combat
                .ledge_seek_tick
                .is_none_or(|last| state.delivery.raw_tick.wrapping_sub(last) >= 30)
            && state
                .combat
                .ledge_position
                .as_ref()
                .is_none_or(|p| p.spot().is_none()),
        observe_ledge: config.assist.enabled && state.combat.ledge_active,
        preview_start: preview_selected && !file_ledge_timeline,
        continue_ledge_response: state
            .combat
            .ledge
            .as_ref()
            .is_some_and(LedgeTrap::needs_response_observation),
        literal_ledge_timeline: state
            .combat
            .ledge
            .as_ref()
            .is_some_and(LedgeTrap::file_inputs_only),
        file_ledge_timeline,
        ground_ledge_timeline: state
            .combat
            .ledge
            .as_ref()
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
fn resolve_observation_setup(
    index: i32,
    session_ticket: SessionTicket,
    fighter_kind: i32,
    config: Config,
) -> Option<(Config, u64, ObservationNeeds)> {
    let (config, setup_sequence, needs) = {
        let state = STATE.lock().ok()?;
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
fn snapshot_observation_policy(
    fighter_kind: i32,
    native_status: i32,
    config: &Config,
) -> ObservationPolicySnapshot {
    STATE
        .lock()
        .ok()
        .map_or_else(ObservationPolicySnapshot::default, |state| {
            let menu = state
                .presentation
                .settings_menu
                .as_ref()
                .and_then(|menu| menu.for_fighter(fighter_kind));
            let counter_config = menu.and_then(|menu| menu.counter_config(fighter_kind));
            let spacing_held = menu.is_some_and(|menu| menu.auto_spacing_held());
            let counter_held = menu.is_some_and(|menu| menu.counter_held());
            let automatic_suspended = state.session_route.fighter_kind != Some(fighter_kind)
                || state.combat.ledge_active
                || menu.is_some_and(|menu| menu.reserves_automatic_modes());
            let rules = (!automatic_suspended)
                .then(|| menu.and_then(|menu| menu.rule_config()))
                .flatten();
            let dodge_enabled = menu.is_some_and(|menu| menu.grab_dodge_enabled())
                && (!automatic_suspended
                    || (spacing_held || counter_held)
                        && state.session_route.fighter_kind == Some(fighter_kind)
                        && !state.combat.ledge_active);
            let grabs_enabled =
                !automatic_suspended && menu.is_some_and(|menu| menu.out_of_shield_enabled());
            let event_mask = kirby_assist_core::reaction_rules::AutomaticEvent::enabled_mask(
                rules.is_some(),
                grabs_enabled,
                dodge_enabled,
            );
            let cached_rules = (!automatic_suspended)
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
                            kirby_assist_core::reaction_rules::AutomaticEvent::ShieldBackup,
                        )
                        .is_some()
                        && !rules.automatic_needs_up_special(
                            1 << kirby_assist_core::reaction_rules::AutomaticEvent::ShieldBackup
                                .index(),
                        )
                });
            let (rule_target, dodge_follow, automatic_sequence_committed, up_b_receipt) =
                if automatic_suspended {
                    (
                        None,
                        if dodge_enabled {
                            state
                                .survival
                                .spot_dodge
                                .as_ref()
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
                            .rule_engine
                            .as_ref()
                            .and_then(|engine| engine.target()),
                        state
                            .survival
                            .spot_dodge
                            .as_ref()
                            .and_then(|dodge| dodge.follow_target()),
                        state
                            .combat
                            .rule_engine
                            .as_ref()
                            .is_some_and(|engine| engine.committed())
                            || state.survival.oos.configured_committed()
                                && !state.survival.oos.grab_delivery_pending()
                            || state.survival.spot_dodge.as_ref().is_some_and(|dodge| {
                                dodge.punish_pending() && !dodge.grab_delivery_pending()
                            }),
                        state.survival.oos.up_b_receipt_pending()
                            || state
                                .combat
                                .rule_engine
                                .as_ref()
                                .is_some_and(|engine| engine.up_b_receipt_pending())
                            || state
                                .survival
                                .spot_dodge
                                .as_ref()
                                .is_some_and(|dodge| dodge.up_b_receipt_pending()),
                    )
                };
            let rules_ground = ground_watch.map(|(distance, height)| {
                (
                    distance,
                    height,
                    state
                        .combat
                        .rule_engine
                        .as_ref()
                        .is_some_and(|engine| engine.needs_ground())
                        || state.survival.oos.needs_ground()
                        || state
                            .survival
                            .spot_dodge
                            .as_ref()
                            .is_some_and(|dodge| dodge.needs_ground()),
                )
            });

            ObservationPolicySnapshot {
                automatic_suspended,
                trip_queued: !automatic_suspended
                    && kirby_followups::watching(&state.combat.trip_followup),
                grab_dodge_enabled: dodge_enabled,
                posture_modes: if !automatic_suspended {
                    let (crouch, menu_turn) =
                        menu.map_or((false, false), |menu| menu.posture_modes());
                    (
                        crouch,
                        menu_turn || config.auto_turn_tilts_active && config.auto_turn_tilts.any(),
                    )
                } else {
                    (false, false)
                },
                roster_missing: state
                    .session_route
                    .ledge_roster
                    .is_none_or(|(_, observed_tick)| observed_tick != state.delivery.raw_tick),
                counter_config,
                counter_enabled: counter_config.is_some(),
                counter_held,
                spacing_held,
                oos_enabled: grabs_enabled,
                oos_target: if automatic_suspended {
                    None
                } else {
                    state.survival.oos.target()
                },
                rules_on: rules.is_some(),
                rule_target,
                dodge_follow,
                automatic_sequence_committed,
                up_b_receipt,
                rules_ground,
                simple_starts: rules.map_or([None; 3], |rules| rules.simple_starts()),
                dodge_lookahead: menu.map_or(kirby_assist_core::spot_dodge::LOOKAHEAD, |menu| {
                    menu.dodge_lookahead()
                }),
                manual_input_epoch: state.delivery.action_owner.physical_inputs().epoch(),
                analysis_settings: menu
                    .map_or(Default::default(), |menu| menu.fighter_tuning(fighter_kind)),
                automatic_limits: menu.map_or([None; 3], |menu| menu.automatic_limits()),
                dodge_direct_up_b: menu
                    .and_then(|menu| menu.grab_dodge_sequence())
                    .is_none_or(kirby_assist_core::reaction_rules::starts_direct_up_b),
                want_up_special,
                ordinary_backup,
                self_shielded: state.delivery.action_owner.policy_inputs().shield_held()
                    || matches!(
                        native_status,
                        kirby_assist_core::native_states::GUARD_ON
                            ..=kirby_assist_core::native_states::GUARD_DAMAGE
                    ),
            }
        })
}
/// Refreshes the master state for the specified controller, returning the readiness status if available.
/// Represents an observation of a fighter, including its object ID, index, session ticket, fighter kind, and tick timestamp.
/// Immutable identity and callback context captured before native observation begins.
struct FighterObservation {
    /// Native battle-object identifier.
    object_id: u32,
    /// Selected controller-array index.
    index: i32,
    /// Session-generation ticket captured for publication validation.
    session_ticket: SessionTicket,
    /// Fighter kind used to resolve fighter-specific policy.
    fighter_kind: i32,
    /// Local scheduler tick captured for this observation.
    tick: i64,
}

/// Represents a publication of an observation, including the session ticket, index, tick timestamp, and setup sequence.
/// Freshness fence carried from observation setup through state publication.
struct ObservationPublication {
    /// Session-generation ticket associated with the observation.
    session_ticket: SessionTicket,
    /// Controller index associated with the observation.
    index: i32,
    /// Input tick associated with the observation.
    tick: i64,
    /// Sequence number captured before native reads.
    setup_sequence: u64,
}
/// Provides methods for working with observation publications, including checking if they are current.
impl ObservationPublication {
    /// Checks whether this pass still matches the active session and object.
    fn is_current(&self, state: &State) -> bool {
        self.accepts_at(state, self.setup_sequence)
    }
    /// Validates the session plus observation-sequence fence before publication.
    fn accepts_at(&self, state: &State, sequence: u64) -> bool {
        state.session_route.session.accepts(self.session_ticket)
            && state.session_route.mapping_index == Some(self.index)
            && kirby_assist_core::observation::observation_inputs_current(
                sequence,
                state.session_route.observation_sequence,
                self.tick,
                state.delivery.raw_tick,
            )
            && RUNTIME_ENABLED.load(Ordering::Acquire)
    }
}
/// Refreshes the observation roster if necessary, based on the requested state, active consumer status, and the current publication.
unsafe fn refresh_observation_roster(
    discover_roster: bool,
    needs: &ObservationNeeds,
    policy: &ObservationPolicySnapshot,
    own: &NativeObservationBasics,
    flags: &AutomaticFlags,
    publication: &ObservationPublication,
) {
    let defense = policy.grab_dodge_enabled || policy.oos_enabled;
    let roll_read =
        flags.scope.acquire && (policy.rules_on || policy.oos_enabled) || flags.scope.follow;
    let requested = discover_roster
        || needs.observe_spacing
        || policy.counter_enabled
        || needs.preview_start
        || policy.roster_missing
            && (policy.rules_on || defense || policy.posture_modes.1 || policy.counter_enabled);
    let active_consumer = needs.observe_ledge
        || needs.observe_spacing
        || flags.trip_watch
        || own.damage_stop
        || roll_read
        || policy.posture_modes.1
        || policy.posture_modes.0
        || defense && flags.scope.acquire
        || policy.counter_enabled;
    if !requested || !active_consumer {
        return;
    }
    let needs_roster = STATE.lock().ok().is_some_and(|state| {
        state
            .session_route
            .ledge_roster
            .is_none_or(|(_, observed_tick)| observed_tick != publication.tick)
    });
    if !needs_roster {
        return;
    }
    let roster = fighter_ids();
    if let Ok(mut state) = STATE.lock() {
        if publication.is_current(&state) {
            state.session_route.ledge_roster = roster.map(|ids| (ids, publication.tick));
        }
    }
}
/// Begins a full observation of a fighter, updating the state with the associated object, fighter kind, and observation sequence. Returns the new observation sequence if successful.
fn begin_full_observation(
    publication: &ObservationPublication,
    object_id: u32,
    fighter_kind: i32,
    native_status: i32,
    discover_roster: bool,
) -> Option<u64> {
    let mut state = STATE.lock().ok()?;
    if !publication.is_current(&state) {
        return None;
    }
    if state
        .session_route
        .associated_object
        .is_some_and(|previous| previous != object_id)
        || state
            .session_route
            .fighter_kind
            .is_some_and(|previous| previous != fighter_kind)
    {
        state.cancel();
    }
    state.combat.ledge_visits.set_owner(object_id, fighter_kind);
    state.session_route.associated_object = Some(object_id);
    state.session_route.fighter_kind = Some(fighter_kind);
    state.presentation.menu_fighter_kind = Some(fighter_kind);
    if native_status == kirby_assist_core::native_states::status::ENTRY
        && !state.presentation.menu_battle_active
    {
        state.presentation.menu_intro_object = Some(object_id);
    }
    state
        .session_route
        .observation_setup
        .complete(publication.tick, discover_roster);
    if state.delivery.evaluated_tick == Some(publication.tick)
        && state.session_route.observed_object == Some(object_id)
    {
        return None;
    }
    state.session_route.observation_sequence =
        state.session_route.observation_sequence.wrapping_add(1);
    Some(state.session_route.observation_sequence)
}
/// Admits a fighter observation, validating the object and controller index, and updating the state with the observation if successful. Returns the fighter observation if applicable.
unsafe fn admit_fighter_observation(
    object: *mut game::Object,
    discover_roster: bool,
) -> Option<FighterObservation> {
    if object.is_null() {
        return None;
    }
    // The callback owns a live accessor. Reject inactive/recycled identities
    // before dereferencing any ControlModule or other fighter module pointers.
    let object_id = game::battle_object_id(object);
    if object_id >> 28 != kirby_assist_core::battle_objects::OBJECT_CATEGORY_FIGHTER
        || !game::is_active(object_id)
        || game::module_accessor(object_id) != object
    {
        return None;
    }
    // ControlModule +0x118 -> +0x58 -> +8 -> index at +8.
    // A direct ControlModule+8 read does not resolve the controller index.
    let Some(index) = controller_index(object.cast()) else {
        return None;
    };
    // Nonselected/remote callbacks may share human metadata. They cannot
    // initialize policies, cache opponents or renew the local menu presence.
    if STATE
        .lock()
        .ok()
        .is_none_or(|state| state.session_route.mapping_index != Some(index))
    {
        return None;
    }
    // CPU actors cannot establish participation even if they share a default
    // input index. Arena roster slots are not physical controller identities.
    if !human_fighter(object) {
        return None;
    }
    let session_ticket = live_match_ticket()?;
    let fighter_kind = game::fighter_kind(object_id);
    let (tick, target) = {
        let mut state = STATE.lock().ok()?;
        if !state.session_route.session.accepts(session_ticket) {
            return None;
        }
        let now = Instant::now();
        state.session_route.human_routes[index as usize] = Some((object_id, now));
        let tick = state.delivery.raw_tick;
        // Keep controller discovery fresh, but skip setup already rejected by
        // the publication guard below. A callback must still refresh the roster
        // after a mapper-only observation, so do not skip that discovery pass.
        if state.session_route.mapping_index == Some(index)
            && state.delivery.evaluated_tick == Some(tick)
            && state.session_route.observed_object == Some(object_id)
            && state.session_route.associated_object == Some(object_id)
            && state.session_route.fighter_kind == Some(fighter_kind)
            && !state
                .session_route
                .observation_setup
                .needed(tick, true, discover_roster)
        {
            return None;
        }
        (tick, state.session_route.mapping_index)
    };
    if target != Some(index) {
        return None;
    }
    // Menus/recording may still issue fighter callbacks. Do not regenerate
    // proposals or advance recipes while Training owns the selected input.
    if TRAINING_PASSTHROUGH.load(Ordering::Relaxed) && game::is_training_mode() {
        return None;
    }
    Some(FighterObservation {
        object_id,
        index,
        session_ticket,
        fighter_kind,
        tick,
    })
}
/// Copied native tech eligibility for one policy evaluation.
#[derive(Clone, Copy)]
struct TechObservation {
    /// Remaining clatter duration reported by native state.
    clatter_remaining: f32,
    /// Whether clatter behavior applies to the current situation.
    clatter: bool,
    /// Effective Auto Tech mode after menu and startup settings.
    auto_tech_enabled: bool,
    /// Native eligibility result.
    assessment: tech::TechAssessment,
    /// Guard already consumed by the fighter, not merely written by the mapper.
    native_guard: bool,
    /// Remaining native hitstun advances even when the damage pose is frozen.
    reaction_remaining: Option<f32>,
    /// Whether a collision is currently predicted inside the tech window.
    tech: bool,
}

/// Represents the basic native observation of a fighter, including status, situation, motion details, and input blocking information.
/// Small copy of fighter state needed to construct policy contexts.
#[derive(Clone, Copy, Default)]
struct NativeObservationBasics {
    /// Native fighter status kind.
    status: i32,
    /// Native ground/air situation kind.
    situation: i32,
    /// Whether native game stop is active.
    stopped: bool,
    /// Current native motion frame.
    motion_frame: f32,
    /// Current native motion identifier.
    motion_kind: u64,
    /// Current native motion rate.
    motion_rate: f32,
    /// Explicit queue compensation for file sequence playback.
    sequence_input_delay: f32,
    shield_stun_frames: Option<i32>,
    /// Whether damage-stop state is active.
    damage_stop: bool,
}
impl NativeObservationBasics {
    /// The pose every `GameplayContext` of this observation starts from.
    fn gameplay_context(&self) -> GameplayContext {
        GameplayContext {
            gameplay: true,
            status: self.status,
            situation: self.situation,
            stopped: self.stopped,
            motion_kind: self.motion_kind,
            motion_frame: self.motion_frame,
            motion_rate: self.motion_rate,
            sequence_input_delay: self.sequence_input_delay,
            shield_stun_frames: self.shield_stun_frames,
            ..GameplayContext::default()
        }
    }
}
/// Observes the basic native state of a fighter, including status, situation, motion details, and input blocking information. Returns a `NativeObservationBasics` struct with the observed values.
unsafe fn observe_native_basics(
    reads: &frame::FrameReads,
    object: *mut game::Object,
    config: &Config,
) -> NativeObservationBasics {
    let mut basics = NativeObservationBasics {
        status: reads.status_kind(object),
        situation: reads.situation_kind(object),
        stopped: reads.is_stop(object),
        motion_frame: reads.motion_frame(object),
        motion_kind: reads.motion_kind(object),
        motion_rate: reads.motion_rate(object),
        sequence_input_delay: f32::from(config.sequence_input_delay_frames),
        ..NativeObservationBasics::default()
    };
    if basics.status == kirby_assist_core::native_states::GUARD_DAMAGE {
        basics.shield_stun_frames = Some(game::work_int(
            object,
            kirby_assist_core::native_states::work_ids::FIGHTER_STATUS_GUARD_DAMAGE_WORK_INT_STIFF_FRAME,
        ));
    }
    basics.damage_stop = kirby_assist_core::config::AUTO_DAMAGE_STICK_ENABLED
        && (config.auto_sdi || config.auto_di.enabled)
        && (kirby_assist_core::native_states::status::DAMAGE
            ..=kirby_assist_core::native_states::status::DOWN_REFLECT_LR)
            .contains(&basics.status)
        && basics.stopped
        && game::is_damage_stop(object);
    basics
}
/// Observes native auto-tech eligibility and clatter state.
unsafe fn observe_tech_state(
    reads: &frame::FrameReads,
    object: *mut game::Object,
    stopped: bool,
    config: &Config,
    tuning: kirby_assist_core::fighter_tuning::Tuning,
) -> TechObservation {
    // Hitstop freezes native action progress. It differs from cancellation:
    // keep remembered cooldowns/plans while withholding new mash/tech requests.
    let clatter_remaining = game::clatter_time(object, 0);
    let clatter = !stopped && clatter_remaining.is_finite() && clatter_remaining > 0.0;
    let auto_tech_enabled = STATE.lock().ok().is_some_and(|state| {
        state
            .presentation
            .settings_menu
            .as_ref()
            .map_or(config.controls.auto_tech, |menu| {
                menu.auto_tech(config.controls.auto_tech)
            })
    });
    let assessment = assess_tech(
        reads,
        object,
        auto_tech_enabled,
        (config.lookahead + tech::TECH_INPUT_DELAY_FRAMES).min(5.0),
        stopped,
        tuning.tech_body(),
    );
    let tech = !clatter && assessment.contact_in.is_some();
    let (native_guard, reaction_remaining) = tech::input_feedback(object, assessment.status);
    TechObservation {
        clatter_remaining,
        clatter,
        auto_tech_enabled,
        assessment,
        native_guard,
        reaction_remaining,
        tech,
    }
}

/// Statuses with no playable fighter: the observation is cancelled, not sampled.
fn out_of_play(status: i32) -> bool {
    matches!(
        status,
        kirby_assist_core::native_states::status::DEAD
            | kirby_assist_core::native_states::status::REBIRTH
            | kirby_assist_core::native_states::status::STANDBY
            | kirby_assist_core::native_states::status::ENTRY
            ..=kirby_assist_core::native_states::status::LOSE
    )
}
/// Cancels shared assistance state after a failed/stale observation path.
fn cancel_state() {
    if let Ok(mut state) = STATE.lock() {
        state.cancel();
    }
}

/// Grab reach limits for the automatic modes; saved per-mode limits override tuning.
/// Resolved distance and vertical bounds for automatic grab policies.
#[derive(Clone, Copy)]
struct AutoGrabLimits {
    /// Legacy close-grab distance threshold.
    legacy_close: f32,
    /// Primary grab target distance.
    range: f32,
    /// Maximum vertical difference for shield-based grabs.
    shield_height: f32,
    /// Backup grab target distance.
    backup_range: f32,
    /// Backup grab maximum vertical difference.
    backup_height: f32,
}
/// Automatic-mode scope and follow-up watches derived from the policy snapshot.
/// Resolved observation switches and limits for automatic helpers.
#[derive(Clone, Copy)]
struct AutomaticFlags {
    /// Whether a command-grab capture link requires clock observation.
    capture_link: bool,
    /// Scope rules governing automatic observations.
    scope: kirby_assist_core::reaction_rules::AutomaticObservationScope,
    /// Whether Kirby-specific trip observation is enabled.
    trip_kirby: bool,
    /// Whether trip-target watches are active.
    trip_watch: bool,
    /// Resolved automatic grab ranges.
    limits: AutoGrabLimits,
}
/// Read-only inputs of one accepted observation, shared by every stage.
/// Borrows frame-local facts and groups copied state for read-only observation stages.
#[derive(Clone, Copy)]
struct Pass<'a> {
    /// Per-callback cache for native values and roster data.
    reads: &'a frame::FrameReads,
    /// Current fighter accessor, used only during the synchronous pass.
    object: *mut game::Object,
    /// Immutable startup configuration borrowed for this pass.
    config: &'a Config,
    /// Copied battle-object identifier.
    object_id: u32,
    /// Copied fighter kind for profile and tuning lookup.
    fighter_kind: i32,
    /// Precomputed set of required observation queries.
    needs: ObservationNeeds,
    /// Copied menu and policy decisions.
    policy: ObservationPolicySnapshot,
    /// Resolved automatic-mode switches and thresholds.
    flags: AutomaticFlags,
    /// Basic copied native state for the local fighter.
    own: NativeObservationBasics,
    /// Native passive-transition availability and current tech result.
    tech_obs: TechObservation,
}

// This observer reads game facts and publishes input requests; it never changes
// fighter status. Native reads happen outside STATE and publication revalidates
/// Observes the fighter's state, including native reads and session validation. This function never changes fighter status and ensures that the session is revalidated because native reads can re-enter hooks.
pub(super) unsafe fn observe_fighter(object: *mut game::Object, discover_roster: bool) {
    let Some(config) = CONFIG.get().map(Box::as_ref) else {
        return;
    };
    if !config.controls.enabled || !RUNTIME_ENABLED.load(Ordering::Acquire) {
        return;
    }
    let Some(_observation_guard) = FighterObservationGuard::acquire() else {
        return;
    };
    let Some(FighterObservation {
        object_id,
        index,
        session_ticket,
        fighter_kind,
        tick,
    }) = admit_fighter_observation(object, discover_roster)
    else {
        return;
    };
    // Only an accepted local observation needs profile/menu resolution and
    // policy setup. Duplicate command hooks still refresh human routing and
    // presence above, including the existing roster-discovery exception.
    // Training settings are identical to gameplay settings; recording/menu
    // passthrough was handled above. No extra scene query or config identity pass.
    let config = *config;
    let Some((config, setup_sequence, needs)) =
        resolve_observation_setup(index, session_ticket, fighter_kind, config)
    else {
        return;
    };
    let reads = frame::FrameReads::default();
    let own = observe_native_basics(&reads, object, &config);
    // Copy saved-mode flags once; no native queries happen while holding this
    // lock. All readers in this observation use the same configuration snapshot.
    let policy = snapshot_observation_policy(fighter_kind, own.status, &config);
    let flags = derive_automatic_flags(&reads, object, &config, fighter_kind, &own, &policy);
    // A first Down input can need facing before any other assist discovered
    // opponents. Seed once here; ordinary refreshes stay on the existing path.
    let publication = ObservationPublication {
        session_ticket,
        index,
        tick,
        setup_sequence,
    };
    refresh_observation_roster(discover_roster, &needs, &policy, &own, &flags, &publication);
    let Some(observation_sequence) = begin_full_observation(
        &publication,
        object_id,
        fighter_kind,
        own.status,
        discover_roster,
    ) else {
        return;
    };
    if !config.controls.enabled || !game::is_active(object_id) || out_of_play(own.status) {
        cancel_state();
        return;
    }
    let tech_obs = observe_tech_state(
        &reads,
        object,
        own.stopped,
        &config,
        policy.analysis_settings,
    );
    let pass = Pass {
        reads: &reads,
        object,
        config: &config,
        object_id,
        fighter_kind,
        needs,
        policy,
        flags,
        own,
        tech_obs,
    };
    let collected = collect_observations(&pass);
    if let Ok(mut state) = STATE.lock() {
        publish_observation(
            &mut state,
            &pass,
            &collected,
            &publication,
            observation_sequence,
        );
    }
}

/// Derives the automatic-mode scope, Kirby follow-up watches and grab limits
/// from the policy snapshot and the fighter's own pose.
unsafe fn derive_automatic_flags(
    reads: &frame::FrameReads,
    object: *mut game::Object,
    config: &Config,
    fighter_kind: i32,
    own: &NativeObservationBasics,
    policy: &ObservationPolicySnapshot,
) -> AutomaticFlags {
    let NativeObservationBasics {
        status: native_status,
        situation: native_auto_ground,
        stopped: native_auto_stopped,
        ..
    } = *own;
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
    let own_capture_link = if (!automatic_suspended || grab_dodge_enabled)
        && (rules_on
            || oos_enabled
            || grab_dodge_enabled
            || rule_target.is_some()
            || oos_target.is_some()
            || dodge_follow.is_some())
        && (kirby_assist_core::reaction_rules::automatic_start_status(native_status)
            || automatic_sequence_committed
            || native_status == kirby_assist_core::native_states::ESCAPE && dodge_follow.is_some())
    {
        reads.capture_link(object)
    } else {
        false
    };
    let automatic_scope = kirby_assist_core::reaction_rules::AutomaticObservationScope::new(
        automatic_suspended,
        native_status,
        native_auto_ground,
        native_auto_stopped,
        own_capture_link,
        dodge_follow.is_some(),
        automatic_sequence_committed,
    )
    .with_up_b_receipt(
        automatic_suspended,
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
    let legacy_grab_close = if oos_enabled && automatic_limits[1].is_none() {
        let standing = if config.assist.fighter_kind == fighter_kind {
            config.assist.fighter.grab.standing_range
        } else {
            0.
        };
        analysis_settings.auto_grab_ranges(fighter_kind, standing).0
    } else {
        0.
    };
    let auto_grab_range = automatic_limits[1].map_or(legacy_grab_close, |v| v.0);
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
            legacy_close: legacy_grab_close,
            range: auto_grab_range,
            shield_height: auto_shield_height,
            backup_range: auto_backup_range,
            backup_height: auto_backup_height,
        },
    }
}

/// Everything the fighter's observation reads from the game before sampling any policy.
/// Aggregates copied observations for the later policy-sampling stages.
#[derive(Clone, Copy)]
struct Collected {
    /// Optional reaction-rule context and candidate targets.
    rule_observation: Option<RuleObservation>,
    /// Per-event readiness results for simple rules.
    simple_readiness: [bool; 3],
    /// Ledge, trump, and defensive guard facts.
    ledge: LedgeFacts,
    /// Trip, aerial follow-up, and attacker-direction facts.
    combat: CombatFacts,
    /// Posture target and floor-safety facts.
    posture: PostureFacts,
    /// Validated gameplay context for manual actions.
    manual_context: ManualContext,
    /// Vertical velocity copied for combo decisions.
    combo_velocity_y: f32,
    /// Whether dodge-response conditions were satisfied.
    dodge_response_ready: bool,
    /// Spot-dodge context and bounded candidate target array.
    spot_observation: Option<(
        kirby_assist_core::spot_dodge::Context,
        [Option<kirby_assist_core::spot_dodge::Target>; 8],
    )>,
    /// Damage-stop, launch, and survival geometry facts.
    damage: DamageFacts,
    /// Optional out-of-shield response context.
    oos_context: Option<kirby_assist_core::out_of_shield::Context>,
    /// Optional opponent retained for a shield follow-up.
    oos_follow: Option<kirby_assist_core::gameplay::Opponent>,
    /// Optional projectile-reflection mode, context, and threat.
    reflect_observation: Option<ReflectObservation>,
    /// Optional configured melee counter.
    counter_observation: Option<CounterObservation>,
    counter_attacker_poses: [Option<(u32, i32, u64, f32)>; 16],
    spacing_observation: Option<(
        GameplayContext,
        Option<kirby_assist_core::gameplay::Opponent>,
    )>,
    counter_aim_direction: Option<f32>,
}
/// Own context, nearby roll-read targets and the followed actor of the rule pass.
/// Tuple containing current gameplay facts and bounded rule candidates.
type RuleObservation = (
    GameplayContext,
    [Option<kirby_assist_core::roll_read::Target>; 8],
    Option<kirby_assist_core::gameplay::Opponent>,
);
/// The configured reflector mode, its context and the best incoming projectile threat.
/// Tuple pairing reflection configuration, context, and selected projectile threat.
type ReflectObservation = (
    kirby_assist_core::projectile_reflect::Config,
    kirby_assist_core::projectile_reflect::Context,
    Option<kirby_assist_core::projectile_reflect::Threat>,
);
type CounterObservation = (
    kirby_assist_core::auto_counter::Config,
    kirby_assist_core::auto_counter::Context,
    Option<kirby_assist_core::auto_counter::Threat>,
);

/// Collects every native fact the policies need, in the order the native reads
/// must happen. No `STATE` lock is held across a native read.
unsafe fn collect_observations(p: &Pass) -> Collected {
    let Pass {
        reads,
        object,
        object_id,
        own,
        tech_obs: TechObservation { clatter, .. },
        policy:
            ObservationPolicySnapshot {
                grab_dodge_enabled,
                dodge_direct_up_b,
                ..
            },
        flags:
            AutomaticFlags {
                capture_link: own_capture_link,
                scope: automatic_scope,
                ..
            },
        ..
    } = *p;
    // Read native data outside STATE's mutex to avoid re-entrant deadlocks.
    // One bounded roster pass, only while custom rules are enabled. Follow the
    // locked target through recovery without a second scan or stale position.
    let mut rule_observation = collect_rule_observation(p);
    let simple_readiness = collect_simple_readiness(p, rule_observation);
    let oos_readiness = collect_oos_readiness(p, rule_observation);
    let mut ledge = collect_ledge(p);
    let shield_threat = ledge.guard_threat
        || !ledge.guard_ready
            && !own.stopped
            && matches!(
                own.status,
                kirby_assist_core::native_states::GUARD_ON
                    | kirby_assist_core::native_states::GUARD
                    | kirby_assist_core::native_states::GUARD_DAMAGE
            )
            && (rule_observation.is_some() || ledge.observation.is_some())
            && observations::incoming_fighter_attack(
                reads,
                object,
                object_id,
                [reads.pos_x(object), reads.pos_y(object)],
                [reads.speed_x(object), reads.speed_y(object)],
                p.policy.analysis_settings.shield(),
            );
    if let Some((context, _, _)) = rule_observation.as_mut() {
        context.shield_threat = shield_threat;
    }
    if let Some((context, _, _, _)) = ledge.observation.as_mut() {
        context.shield_threat = shield_threat;
    }
    let combat = collect_combat(p);
    let posture = collect_posture(p);
    let manual_context = ManualContext {
        status: p.tech_obs.assessment.status,
        situation: p.tech_obs.assessment.situation,
        motion: own.motion_kind,
        frame: own.motion_frame,
        rate: own.motion_rate,
        stopped: own.stopped || clatter,
        facing: combat.trip_context.facing,
    };
    let combo_velocity_y = if combat.fair_hit_window || combat.fair_pending {
        reads.speed_y(object)
    } else {
        0.0
    };
    let dodge_response_ready = if grab_dodge_enabled && !dodge_direct_up_b {
        !own_capture_link
            && !own.stopped
            && p.tech_obs.assessment.situation
                == kirby_assist_core::native_states::situation::GROUND
            && (automatic_scope.acquire
                || automatic_scope.follow
                    && p.tech_obs.assessment.status == kirby_assist_core::native_states::ESCAPE
                    && game::cancel_enabled(object))
    } else {
        false
    };
    let spot_observation = collect_spot_dodge(p);
    let damage = collect_damage(p, combat.outward);
    let oos_follow = rule_observation.and_then(|(_, _, follow)| follow);
    let oos_context = collect_oos_context(p, oos_readiness, ledge.guard_threat);
    let reflect_observation = collect_reflect(p);
    let counter_observation = collect_counter(p);
    Collected {
        rule_observation,
        simple_readiness,
        ledge,
        combat,
        posture,
        manual_context,
        combo_velocity_y,
        dodge_response_ready,
        spot_observation,
        damage,
        oos_context,
        oos_follow,
        reflect_observation,
        counter_observation,
        counter_attacker_poses: if p.policy.counter_enabled {
            counter::attacker_poses(p.reads, p.object, p.object_id)
        } else {
            [None; 16]
        },
        spacing_observation: collect_spacing(p),
        counter_aim_direction: collect_counter_aim(p),
    }
}

unsafe fn collect_spacing(
    p: &Pass,
) -> Option<(
    GameplayContext,
    Option<kirby_assist_core::gameplay::Opponent>,
)> {
    if !p.policy.spacing_held {
        return None;
    }
    let target = observations::spacing_opponent(p.reads, p.object, p.object_id);
    let position = [p.reads.pos_x(p.object), p.reads.pos_y(p.object)];
    let available = !p.own.stopped
        && !p.tech_obs.clatter
        && !p.reads.capture_link(p.object)
        && !kirby_assist_core::native_states::fighter_sequence_interrupted(
            p.fighter_kind,
            p.own.status,
        );
    let vertical = target.is_some_and(|enemy| {
        (enemy.position[1] - position[1]).abs() > (enemy.position[0] - position[0]).abs()
    });
    let ground_ready = available
        && p.own.situation == kirby_assist_core::native_states::situation::GROUND
        && (matches!(
            p.own.status,
            kirby_assist_core::native_states::status::WAIT
                | kirby_assist_core::native_states::status::WALK
                | kirby_assist_core::native_states::status::TURN
                | kirby_assist_core::native_states::status::SQUAT
                ..=kirby_assist_core::native_states::status::SQUAT_RV
        ) || game::cancel_enabled(p.object))
        && !matches!(
            p.own.status,
            kirby_assist_core::native_states::status::JUMP_SQUAT
                | kirby_assist_core::native_states::status::GUARD_ON
                ..=kirby_assist_core::native_states::status::GUARD_DAMAGE
        );
    let air_ready = available
        && p.own.situation == kirby_assist_core::native_states::situation::AIR
        && (kirby_assist_core::native_states::jump_or_fall(p.own.status)
            || game::cancel_enabled(p.object));
    let context = GameplayContext {
        held: true,
        position,
        facing: p.reads.facing(p.object),
        velocity: [p.reads.speed_x(p.object), p.reads.speed_y(p.object)],
        can_control: available
            && (p.own.situation == kirby_assist_core::native_states::situation::GROUND
                && matches!(p.own.status, kirby_assist_core::native_states::status::WAIT
                ..=kirby_assist_core::native_states::status::TURN_RUN_BRAKE
                | kirby_assist_core::native_states::status::SQUAT
                    ..=kirby_assist_core::native_states::status::SQUAT_RV)
                || kirby_assist_core::native_states::jump_or_fall(p.own.status)),
        safe_ground: if available
            && p.own.situation == kirby_assist_core::native_states::situation::GROUND
        {
            p.reads
                .ground_support(p.object, position, p.reads.speed_x(p.object))
        } else {
            [false; 2]
        },
        can_tilt: ground_ready
            && game::transition_enabled(
                p.object,
                if vertical {
                    kirby_assist_core::native_states::transition_terms::CONT_ATTACK_HI3
                } else {
                    kirby_assist_core::native_states::transition_terms::CONT_ATTACK_S3
                },
            ),
        can_down_tilt: ground_ready
            && game::transition_enabled(
                p.object,
                kirby_assist_core::native_states::transition_terms::CONT_ATTACK_LW3,
            ),
        can_air_attack: air_ready
            && game::transition_enabled(
                p.object,
                kirby_assist_core::native_states::transition_terms::CONT_ATTACK_AIR,
            ),
        ..p.own.gameplay_context()
    };
    Some((context, target))
}

fn sample_spacing(state: &mut State, p: &Pass, c: &Collected, tick: i64) {
    let held = state
        .presentation
        .settings_menu
        .as_ref()
        .is_some_and(|m| m.auto_spacing_held())
        && state.delivery.action_owner.allows(Owner::Spacing);
    if let Some((context, target)) = c.spacing_observation.filter(|_| held) {
        let config = p.policy.analysis_settings.auto_spacing(p.fighter_kind);
        state.combat.spacing_output = state
            .combat
            .spacing
            .get_or_insert_with(Default::default)
            .sample(tick, true, config, context, target);
    } else {
        let dodge_interrupt = state
            .presentation
            .settings_menu
            .as_ref()
            .is_some_and(|m| m.auto_spacing_held())
            && state.delivery.action_owner.current_owner() == Some(Owner::GrabDodge);
        if !dodge_interrupt {
            state.combat.spacing = None;
        }
        state.combat.spacing_output = Default::default();
        state.delivery.action_owner.release(Owner::Spacing);
    }
}

/// The one bounded rule-target pass: own context, nearby targets and the followed actor.
unsafe fn collect_rule_observation(p: &Pass) -> Option<RuleObservation> {
    let Pass {
        reads,
        object,
        object_id,
        policy:
            ObservationPolicySnapshot {
                rules_on,
                rule_target,
                oos_enabled,
                oos_target,
                dodge_follow,
                automatic_sequence_committed,
                rules_ground,
                self_shielded,
                manual_input_epoch,
                want_up_special,
                ..
            },
        flags:
            AutomaticFlags {
                capture_link: own_capture_link,
                scope: automatic_scope,
                limits,
                ..
            },
        own: own @ NativeObservationBasics { stopped, .. },
        tech_obs:
            TechObservation {
                clatter,
                assessment,
                ..
            },
        ..
    } = *p;
    let pressure_on = oos_enabled;
    let AutoGrabLimits {
        range: auto_grab_range,
        shield_height: auto_shield_height,
        backup_range: auto_backup_range,
        backup_height: auto_backup_height,
        ..
    } = limits;
    let airborne_reaction = rules_on && !p.policy.automatic_suspended && !stopped && !clatter
        && assessment.situation == kirby_assist_core::native_states::situation::AIR
        && !reads.capture_link(object)
        && (kirby_assist_core::native_states::jump_or_fall(assessment.status)
            || kirby_assist_core::native_states::airborne_damage_input(assessment.status, assessment.situation,
                Some(game::work_float(object,
                    kirby_assist_core::native_states::work_ids::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_REACTION_FRAME))));
    if automatic_scope.acquire && (rules_on || pressure_on)
        || airborne_reaction
        || rule_target.is_some()
        || oos_target.is_some()
        || dodge_follow.is_some()
    {
        let (targets, follow) =
            if !clatter && (automatic_scope.observe_targets() || airborne_reaction) {
                observations::rule_targets(
                    reads,
                    object,
                    object_id,
                    observations::RuleTargetQuery {
                        follow: rule_target.or(oos_target).or(dodge_follow),
                        grab_range: (oos_enabled && self_shielded && automatic_scope.acquire)
                            .then_some([
                                auto_grab_range.max(auto_backup_range),
                                auto_shield_height.max(auto_backup_height),
                            ]),
                        shield_fallback: self_shielded,
                        watch_events: rules_on && (automatic_scope.acquire || airborne_reaction),
                        sequence_follow: automatic_sequence_committed,
                    },
                )
            } else {
                ([None; 8], None)
            };
        let position = [reads.pos_x(object), reads.pos_y(object)];
        let velocity = [reads.speed_x(object), reads.speed_y(object)];
        let rule_needs_ground = rule_needs_ground_observation(
            rules_ground,
            rule_target.is_some() || oos_target.is_some(),
            &targets,
            position,
            dodge_follow.is_some(),
            follow.as_ref(),
        );
        let needs_ground = assessment.situation
            == kirby_assist_core::native_states::situation::GROUND
            && rule_needs_ground;
        Some((
            GameplayContext {
                held: true,
                manual_input_epoch,
                can_air_attack: airborne_reaction,
                position,
                velocity,
                facing: reads.facing(object),
                previous_status: reads
                    .previous_status(object, game::LATEST_PREVIOUS_STATUS_HISTORY_INDEX),
                // Only admit a new grounded Up-B reaction when the native game
                // can accept it now; ordinary reaction tapes use their own readiness.
                can_act: want_up_special
                    && !own_capture_link
                    && !clatter
                    && !stopped
                    && assessment.situation == kirby_assist_core::native_states::situation::GROUND
                    && (automatic_scope.acquire
                        || automatic_scope.follow
                            && assessment.status == kirby_assist_core::native_states::ESCAPE
                            && game::cancel_enabled(object))
                    && game::transition_enabled(
                        object,
                        kirby_assist_core::native_states::transition_terms::CONT_SPECIAL_HI,
                    ), // CONT_SPECIAL_HI
                ground_brake: if assessment.situation
                    == kirby_assist_core::native_states::situation::GROUND
                    && rule_needs_ground
                {
                    reads.ground_brake(object)
                } else {
                    None
                },
                safe_ground: if needs_ground {
                    reads.ground_support(object, position, velocity[0])
                } else {
                    [false; 2]
                },
                ..own.gameplay_context()
            },
            targets,
            follow,
        ))
    } else {
        None
    }
}

/// Per-event readiness is computed outside STATE, only for an actual nearby
/// candidate. Ordinary fighter recipes never depend on Up-B availability.
unsafe fn collect_simple_readiness(
    p: &Pass,
    rule_observation: Option<RuleObservation>,
) -> [bool; 3] {
    let Pass {
        object,
        policy: ObservationPolicySnapshot { simple_starts, .. },
        ..
    } = *p;
    rule_observation
        .as_ref()
        .map_or([false; 3], |(context, targets, _)| {
            kirby_assist_core::reaction_rules::simple_readiness(
                simple_starts,
                *context,
                targets,
                || {
                    game::transition_enabled(object, kirby_assist_core::native_states::transition_terms::CONT_CATCH) // CONT_CATCH
                || game::transition_enabled(object, kirby_assist_core::native_states::transition_terms::CONT_JUMP_SQUAT_BUTTON) // CONT_JUMP_SQUAT_BUTTON
                },
            )
        })
}

/// Query grab/OOS readiness only with a current vulnerable target or active attempt.
/// Returns shield-ready, can-grab, can-jump and can-up-special.
unsafe fn collect_oos_readiness(
    p: &Pass,
    rule_observation: Option<RuleObservation>,
) -> (bool, bool, bool, bool) {
    let Pass {
        object,
        policy:
            ObservationPolicySnapshot {
                oos_enabled,
                oos_target,
                self_shielded,
                ordinary_backup,
                ..
            },
        flags: AutomaticFlags {
            scope: automatic_scope,
            ..
        },
        own: NativeObservationBasics { stopped, .. },
        tech_obs: TechObservation { assessment, .. },
        ..
    } = *p;
    if oos_enabled
        && automatic_scope.acquire
        && (oos_enabled || oos_target.is_some())
        && assessment.situation == kirby_assist_core::native_states::situation::GROUND
        && kirby_assist_core::out_of_shield::ground_grab_state(assessment.status)
        && (oos_target.is_some()
            || rule_observation.as_ref().is_some_and(|(_, targets, _)| {
                targets
                    .iter()
                    .flatten()
                    .any(|t| t.vulnerable_in == Some(0.))
            }))
    {
        let ready = !stopped
            && (assessment.status != kirby_assist_core::native_states::GUARD_DAMAGE
                || game::work_int(
                    object,
                    kirby_assist_core::native_states::work_ids::FIGHTER_STATUS_GUARD_DAMAGE_WORK_INT_STIFF_FRAME,
                ) <= 0);
        (
            ready,
            ready
                && kirby_assist_core::out_of_shield::automatic_grab_ready_with_shield(
                    assessment.status,
                    self_shielded,
                    |term| game::transition_enabled(object, term),
                ),
            ready
                && ordinary_backup
                && self_shielded
                && (game::transition_enabled(
                    object,
                    kirby_assist_core::native_states::transition_terms::CONT_JUMP_SQUAT_BUTTON,
                ) || game::transition_enabled(
                    object,
                    kirby_assist_core::native_states::transition_terms::CONT_JUMP_SQUAT,
                )),
            ready && self_shielded && rule_observation.as_ref().is_some_and(|(c, _, _)| c.can_act),
        )
    } else {
        (false, false, false, false)
    }
}

/// Own-fighter and opponent facts for the ledge, trump and defensive-guard policies.
/// Copied candidate, timeline, and guard readiness data for ledge policies.
#[derive(Clone, Copy)]
struct LedgeFacts {
    /// Best observed ledge opponent, when available.
    opponent: Option<kirby_assist_core::gameplay::Opponent>,
    /// Optional copied context for ledge/trump/ground rules.
    observation: Option<LedgeObservation>,
    /// Whether native guard input is available for a ledge response.
    guard_ready: bool,
    /// Whether an incoming threat requires defensive guard.
    guard_threat: bool,
    guard_context: Option<GameplayContext>,
}
/// Own context, the ledge opponent, the trump edge and the locked ground spot.
/// Tuple of ledge gameplay context, followed actor, edge, and ground spot.
type LedgeObservation = (
    GameplayContext,
    Option<kirby_assist_core::gameplay::Opponent>,
    Option<[f32; 2]>,
    Option<kirby_assist_core::ledge_position::LedgeSpot>,
);

// Observation stage: build ordinary Rust values from read-only game calls.
// Startup/cancel/hit-status queries describe the real game; they do not
// make an input legal. The core uses these values to decide what to request.
// Full movement/ledge queries (including ground rays) are demand-driven.
// Stick-click/Y shortcuts use the existing motion sample, without ground rays.
/// Collects native ledge, opponent, and response facts for this pass.
/// # Safety
/// The pass must contain current validated native object references for its lifetime.
unsafe fn collect_ledge(p: &Pass) -> LedgeFacts {
    let Pass {
        reads,
        object,
        object_id,
        fighter_kind,
        config,
        needs:
            ObservationNeeds {
                find_trump_edge,
                find_trap_edge,
                observe_ledge,
                continue_ledge_response,
                literal_ledge_timeline,
                file_ledge_timeline,
                ground_ledge_timeline,
                observe_trump,
                observe_guard,
                ..
            },
        policy:
            ObservationPolicySnapshot {
                manual_input_epoch,
                analysis_settings,
                ..
            },
        own:
            own @ NativeObservationBasics {
                status: native_status,
                stopped,
                motion_rate: timing_rate,
                ..
            },
        tech_obs:
            TechObservation {
                clatter,
                assessment,
                ..
            },
        ..
    } = *p;
    let mut guard_threat = false;
    let mut guard_ready = false;
    // Status-gated opponent acquisition comes first. Unrelated enemies stop at
    // their status checks; a ledge grab/getup gets full facts in this same pass.
    let ledge_opponent = if observe_ledge
        && literal_ledge_timeline
        && kirby_assist_core::ledge_trap::needs_opponent_clock(native_status, timing_rate)
    {
        observations::tracked_ledge_clock(reads)
    } else {
        (observe_ledge && !literal_ledge_timeline)
            .then(|| nearest_ledge_opponent(reads, object, object_id, config.assist))
            .flatten()
    };
    let response_observation = observe_ledge
        && !file_ledge_timeline
        && (ledge_opponent.is_some() || continue_ledge_response);
    let spatial_timeline = observe_ledge && ground_ledge_timeline;
    let position_observation = observe_ledge
        && !file_ledge_timeline
        && config.assist.auto_position
        && !config.assist.manual_spacing
        && !config.assist.distance_agnostic;
    let ledge_observation = if observe_ledge || observe_trump || observe_guard {
        let position = [reads.pos_x(object), reads.pos_y(object)];
        let velocity = [reads.speed_x(object), reads.speed_y(object)];
        let guard_armed = observe_guard
            && !file_ledge_timeline
            && assessment.situation == kirby_assist_core::native_states::situation::GROUND
            && !kirby_assist_core::native_states::fighter_sequence_interrupted(
                fighter_kind,
                assessment.status,
            )
            && !clatter;
        if guard_armed {
            // CONT_GUARD_ON, verified in pinned skyline-smash lua_const.rs.
            // Existing guard/shieldstun can retain ZR even during hitstop.
            guard_ready = matches!(
                assessment.status,
                kirby_assist_core::native_states::GUARD_ON
                    | kirby_assist_core::native_states::GUARD
                    | kirby_assist_core::native_states::GUARD_DAMAGE
            ) || (!stopped
                && game::transition_enabled(
                    object,
                    kirby_assist_core::native_states::transition_terms::CONT_GUARD_ON,
                ));
            guard_ready &= !kirby_assist_core::action_owner::native_grab_active(assessment.status)
                && !reads.capture_link(object);
            guard_threat = observations::incoming_fighter_attack(
                reads,
                object,
                object_id,
                position,
                velocity,
                analysis_settings.shield(),
            );
        }
        // File actions are literal inputs; do not query move startup/readiness.
        let context = GameplayContext {
            manual_input_epoch,
            position,
            velocity,
            ground_brake: if response_observation || spatial_timeline || position_observation {
                reads.ground_brake(object)
            } else {
                None
            },
            facing: reads.facing(object),
            previous_status: reads
                .previous_status(object, game::LATEST_PREVIOUS_STATUS_HISTORY_INDEX),
            safe_ground: if assessment.situation
                == kirby_assist_core::native_states::situation::GROUND
                && (response_observation
                    || spatial_timeline
                    || observe_trump
                    || position_observation)
            {
                reads.ground_support(object, position, velocity[0])
            } else {
                [false, false]
            },
            ..own.gameplay_context()
        };
        // The trump uses the current fighter's floor geometry, independently of the
        // opponent roster or Y acquisition range. Query native rays outside STATE.
        let edge = if find_trump_edge
            && turbo_movement_allowed(context.status, context.situation, stopped)
            && !clatter
        {
            nearest_floor_edge(position, context.facing, |probe| {
                let origin = game::Vector2 {
                    x: probe[0],
                    y: probe[1] + 2.0,
                };
                let delta = game::Vector2 { x: 0.0, y: -6.0 };
                game::ray_check(object, &origin, &delta, true) != 0
            })
        } else {
            None
        };
        let spot = if find_trap_edge
            && turbo_movement_allowed(context.status, context.situation, stopped)
            && !clatter
        {
            nearest_ground_ledge(
                position,
                context.facing,
                |probe| {
                    let origin = game::Vector2 {
                        x: probe[0],
                        y: probe[1] + 2.0,
                    };
                    let delta = game::Vector2 { x: 0.0, y: -6.0 };
                    game::ray_check(object, &origin, &delta, true) != 0
                },
                config.assist.stand_distance,
            )
        } else {
            None
        };
        Some((context, ledge_opponent, edge, spot))
    } else {
        None
    };
    LedgeFacts {
        opponent: ledge_opponent,
        observation: ledge_observation.filter(|_| observe_ledge || observe_trump),
        guard_ready,
        guard_threat,
        guard_context: ledge_observation.map(|(context, _, _, _)| context),
    }
}

/// Kirby follow-up contexts and the attacker direction used by SDI/DI.
/// Copied target and movement facts for combat and launch policies.
#[derive(Clone, Copy)]
struct CombatFacts {
    /// Native-compatible Kirby trip target context.
    trip_context: kirby_assist_core::kirby::TripContext,
    /// Native-compatible fair follow-up context.
    fair_context: kirby_assist_core::kirby::FairContext,
    /// Whether a fair follow-up request is pending.
    fair_pending: bool,
    /// Whether a fair hit window is currently active.
    fair_hit_window: bool,
    /// Signed attacker direction used for outward DI.
    outward: f32,
}

/// Builds copied combat-target and attack-threat facts from the pass.
/// # Safety
/// Native object references in the pass must remain valid during this synchronous collection.
unsafe fn collect_combat(p: &Pass) -> CombatFacts {
    let Pass {
        reads,
        object,
        object_id,
        fighter_kind,
        config,
        policy:
            ObservationPolicySnapshot {
                automatic_suspended,
                ..
            },
        flags:
            AutomaticFlags {
                trip_kirby,
                trip_watch,
                ..
            },
        own:
            NativeObservationBasics {
                stopped,
                motion_frame: ledge_motion_frame,
                motion_kind: own_motion_kind,
                motion_rate: timing_rate,
                damage_stop,
                ..
            },
        tech_obs: TechObservation { assessment, .. },
        ..
    } = *p;
    let (trip_targets, outward) = if trip_watch || damage_stop {
        combat_targets(reads, object, object_id, trip_watch, damage_stop)
    } else {
        ([None; 8], 0.0)
    };
    let followup_observation = kirby_followups::Observation {
        object: object_id,
        kind: fighter_kind,
        status: assessment.status,
        situation: assessment.situation,
        motion: own_motion_kind,
        frame: ledge_motion_frame,
        rate: timing_rate,
        stopped,
        facing: reads.facing(object),
    };
    let trip_context =
        kirby_followups::trip_context(&followup_observation, trip_kirby, trip_targets);
    let fair_pending = !automatic_suspended
        && STATE
            .lock()
            .ok()
            .is_some_and(|s| kirby_followups::fair_active(&s.combat.fair_followup));
    // Only the still-supported Kirby automatic fair-one follow-up needs hit
    // evidence. Retired manually bound finishers do not widen this window.
    let fair_hit_window = kirby_followups::fair_hit_window(
        automatic_suspended,
        kirby_followups::is_kirby(fighter_kind),
        config.kirby_fair1_smash,
        assessment.status,
        own_motion_kind,
    );
    let fair_context =
        kirby_followups::fair_context(&followup_observation, fair_hit_window, || {
            game::attack_infliction_now(object, game::COLLISION_KIND_MASK_HIT)
        });
    CombatFacts {
        trip_context,
        fair_context,
        fair_pending,
        fair_hit_window,
        outward,
    }
}

/// Opponent side and platform safety for the automatic posture assists.
/// Captures the selected facing target and platform safety result.
#[derive(Clone, Copy)]
struct PostureFacts {
    /// Opponent-relative target side, if an opponent was observed.
    target: Option<f32>,
    /// Whether the proposed posture movement is safe on the current floor.
    floor_safe: bool,
}

/// Collects posture, floor-safety, and manual movement observations.
/// # Safety
/// The pass must contain current validated native object references.
unsafe fn collect_posture(p: &Pass) -> PostureFacts {
    let Pass {
        reads,
        object,
        object_id,
        policy:
            ObservationPolicySnapshot {
                posture_modes,
                analysis_settings,
                ..
            },
        own: NativeObservationBasics { stopped, .. },
        tech_obs:
            TechObservation {
                clatter,
                assessment,
                ..
            },
        ..
    } = *p;
    // Refresh the target for every grounded tilt-turn-eligible observation.
    // Waiting for the previous mapper poll to report `posture_down` created a
    // race for a fresh A + left-stick-down input: the attack could arrive
    // before the target was captured, while C-stick tilt input often had a
    // directional bit available early enough. This remains limited to the
    // existing grounded target gate and never emits an attack or facing write.
    let observe_posture_target = (posture_modes.0
        || posture_modes.1
            && assessment.situation == kirby_assist_core::native_states::situation::GROUND)
        && kirby_assist_core::posture::Posture::needs_configured_target(
            assessment.status,
            assessment.situation,
            stopped || clatter,
        );
    let posture_opponent = if observe_posture_target {
        observations::posture_opponent(reads, object, object_id)
    } else {
        None
    };
    let posture_target = posture_opponent
        .map(|offset| offset[0])
        .filter(|x| x.abs() > 0.5)
        .map(f32::signum);
    // A Down input on a passable platform may drop through. Leave those floors
    // free of automatic Down; walking remains capped on these floors.
    let posture_floor_safe = posture_modes.0
        && assessment.situation == kirby_assist_core::native_states::situation::GROUND
        && kirby_assist_core::posture::Posture::opponent_near_with(
            posture_opponent,
            analysis_settings.value(kirby_assist_core::fighter_tuning::CROUCH_RANGE, 45.),
            analysis_settings.value(kirby_assist_core::fighter_tuning::CROUCH_HEIGHT, 20.),
        )
        && !game::passable_ground(object);
    PostureFacts {
        target: posture_target,
        floor_safe: posture_floor_safe,
    }
}

/// Collects incoming-grab and spot-dodge context for an observation pass.
/// # Safety
/// Native objects must be revalidated and remain live during this query.
unsafe fn collect_spot_dodge(
    p: &Pass,
) -> Option<(
    kirby_assist_core::spot_dodge::Context,
    [Option<kirby_assist_core::spot_dodge::Target>; 8],
)> {
    let Pass {
        reads,
        object,
        object_id,
        policy:
            ObservationPolicySnapshot {
                grab_dodge_enabled,
                spacing_held,
                counter_held,
                dodge_follow,
                ..
            },
        flags:
            AutomaticFlags {
                capture_link: own_capture_link,
                scope: automatic_scope,
                ..
            },
        own:
            NativeObservationBasics {
                stopped,
                motion_frame: ledge_motion_frame,
                motion_kind: own_motion_kind,
                motion_rate: timing_rate,
                ..
            },
        tech_obs:
            TechObservation {
                clatter,
                assessment,
                ..
            },
        ..
    } = *p;
    let automatic_scope = if (spacing_held || counter_held) && grab_dodge_enabled {
        kirby_assist_core::reaction_rules::AutomaticObservationScope::new(
            false,
            assessment.status,
            assessment.situation,
            stopped,
            own_capture_link,
            dodge_follow.is_some(),
            false,
        )
    } else {
        automatic_scope
    };
    if grab_dodge_enabled
        && !own_capture_link
        && assessment.situation == kirby_assist_core::native_states::situation::GROUND
        && (automatic_scope.acquire
            || automatic_scope.follow && assessment.status == kirby_assist_core::spot_dodge::ESCAPE)
        && (automatic_scope.acquire
            && kirby_assist_core::spot_dodge::ground_status(assessment.status)
            || assessment.status == kirby_assist_core::spot_dodge::ESCAPE && dodge_follow.is_some())
    {
        // Detect a real grab before querying our dodge transition. Keep the
        // ordinary sample even with no target so pending requests can release.
        let targets = observations::grab_targets(reads, object, object_id);
        Some((
            kirby_assist_core::spot_dodge::Context {
                object: object_id,
                status: assessment.status,
                situation: assessment.situation,
                motion: own_motion_kind,
                frame: ledge_motion_frame,
                rate: timing_rate,
                stopped,
                can_spot_dodge: targets.iter().any(Option::is_some)
                    && !clatter
                    && !stopped
                    && (game::transition_enabled(
                        object,
                        kirby_assist_core::native_states::transition_terms::CONT_ESCAPE,
                    ) || kirby_assist_core::spot_dodge::ground_status(assessment.status)
                        && game::transition_enabled(
                            object,
                            kirby_assist_core::native_states::transition_terms::CONT_GUARD_ON,
                        )),
                position: [reads.pos_x(object), reads.pos_y(object)],
                velocity: [reads.speed_x(object), reads.speed_y(object)],
            },
            targets,
        ))
    } else {
        None
    }
}

/// Hitstop SDI/DI contexts and the blast-zone geometry observed for them.
/// Copied launch and environment inputs for damage survival policies.
#[derive(Clone, Copy)]
struct DamageFacts {
    /// SDI context derived from the current damage-stop observation.
    sdi_context: SdiContext,
    /// Optional DI context for the current launch.
    di_context: Option<kirby_assist_core::auto_di::Context>,
    /// Cached blast-zone bounds used for trajectory analysis.
    geometry: Option<damage::GeometryCache>,
    /// Optional predicted launch trajectory.
    trajectory: Option<kirby_assist_core::auto_di::Trajectory>,
}

/// Collects copied damage-stop, launch, and survival geometry facts.
/// # Safety
/// `p` must refer to the current validated fighter observation.
unsafe fn collect_damage(p: &Pass, outward: f32) -> DamageFacts {
    let Pass {
        reads,
        object,
        object_id,
        config,
        own:
            NativeObservationBasics {
                status: native_status,
                damage_stop,
                ..
            },
        ..
    } = *p;
    let sdi_context = SdiContext {
        object: object_id,
        damage_stop,
        damage_percent: if damage_stop {
            game::damage_percent(object, 0)
        } else {
            0.0
        },
        input_delay: 0.0,
        remaining: if damage_stop {
            game::hitstop_remaining(object)
        } else {
            0
        },
        outward,
    };
    // Read reserved launch velocity only for the damage victim during hitstop.
    // Pinned FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_SPEED_RESERVED_X/Y.
    let di_context = (kirby_assist_core::config::AUTO_DAMAGE_STICK_ENABLED
        && config.auto_di.enabled
        && damage_stop
        && (kirby_assist_core::native_states::status::DAMAGE_FLY
            ..=kirby_assist_core::native_states::status::DAMAGE_FALL)
            .contains(&native_status))
    .then(|| kirby_assist_core::auto_di::Context {
        object: object_id,
        damage_stop,
        remaining: sdi_context.remaining,
        launch: reads.damage_launch(object),
        outward,
    });
    let cached_geometry = STATE.lock().ok().and_then(|s| s.survival.damage_geometry);
    let (damage_geometry, damage_trajectory) = damage::observe(
        reads,
        object,
        object_id,
        damage_stop,
        sdi_context.remaining,
        cached_geometry,
    );
    DamageFacts {
        sdi_context,
        di_context,
        geometry: damage_geometry,
        trajectory: damage_trajectory,
    }
}

/// Collects out-of-shield eligibility and timing facts for current targets.
/// # Safety
/// Native object accessors must remain valid for this synchronous query.
unsafe fn collect_oos_context(
    p: &Pass,
    oos_readiness: (bool, bool, bool, bool),
    guard_threat: bool,
) -> Option<kirby_assist_core::out_of_shield::Context> {
    let Pass {
        reads,
        object,
        object_id,
        fighter_kind,
        policy:
            ObservationPolicySnapshot {
                oos_enabled,
                oos_target,
                ..
            },
        flags: AutomaticFlags {
            scope: automatic_scope,
            ..
        },
        own:
            NativeObservationBasics {
                stopped,
                motion_frame: ledge_motion_frame,
                motion_kind: own_motion_kind,
                motion_rate: timing_rate,
                ..
            },
        tech_obs: TechObservation { assessment, .. },
        ..
    } = *p;
    let guarding = matches!(
        assessment.status,
        kirby_assist_core::native_states::GUARD_ON
            | kirby_assist_core::native_states::GUARD
            | kirby_assist_core::native_states::GUARD_DAMAGE
    );
    ((oos_enabled && (automatic_scope.acquire || guarding)) || oos_target.is_some()).then(|| {
        let threatened = guard_threat
            || oos_enabled
                && guarding
                && !p.own.stopped
                && observations::incoming_fighter_attack(
                    reads,
                    object,
                    object_id,
                    [reads.pos_x(object), reads.pos_y(object)],
                    [reads.speed_x(object), reads.speed_y(object)],
                    p.policy.analysis_settings.shield(),
                );
        kirby_assist_core::out_of_shield::Context {
            object: object_id,
            kind: fighter_kind,
            status: assessment.status,
            motion: own_motion_kind,
            frame: ledge_motion_frame,
            rate: timing_rate,
            stopped,
            grounded: assessment.situation == kirby_assist_core::native_states::situation::GROUND,
            position: [reads.pos_x(object), reads.pos_y(object)],
            facing: reads.facing(object),
            shield_ready: oos_readiness.0,
            can_grab: oos_readiness.1,
            can_jump: oos_readiness.2,
            can_up_special: oos_readiness.3,
            threatened,
        }
    })
}

/// Reads native action activity used to distinguish neutral from committed states.
/// # Safety
/// The supplied pass must contain a live validated fighter accessor.

/// Reflector observation: the configured mode, the tracked projectile and its threat.
unsafe fn collect_reflect(p: &Pass) -> Option<ReflectObservation> {
    let Pass {
        reads,
        object,
        object_id,
        fighter_kind,
        policy:
            ObservationPolicySnapshot {
                automatic_suspended,
                ..
            },
        tech_obs: TechObservation { clatter, .. },
        ..
    } = *p;
    let (configured, target, allowed) = STATE.lock().ok().map_or((None, None, false), |s| {
        (
            s.presentation
                .settings_menu
                .as_ref()
                .and_then(|m| m.reflect_config(fighter_kind)),
            s.combat.reflector.target_key(),
            !automatic_suspended && !clatter && s.delivery.action_owner.allows(Owner::Reflect),
        )
    });
    reflect::observe(
        reads,
        object,
        object_id,
        fighter_kind,
        configured,
        target,
        allowed,
    )
}

unsafe fn collect_counter_aim(p: &Pass) -> Option<f32> {
    if p.own.stopped
        || p.own.status != kirby_assist_core::native_states::status::SPECIAL_LW
        || p.fighter_kind != kirby_assist_core::fighter_kinds::LUCINA
    {
        return None;
    }
    let mut id = {
        let state = STATE.lock().ok()?;
        let menu = state.presentation.settings_menu.as_ref()?;
        if !menu.counter_held()
            || menu
                .fighter_tuning(p.fighter_kind)
                .get(kirby_assist_core::fighter_tuning::COUNTER_AIM_AFTER_ACTIVATION)
                != 1.
        {
            return None;
        }
        state.combat.counter.aim_target()?
    };
    if !game::is_active(id) {
        return None;
    }
    let mut enemy = game::module_accessor(id);
    if enemy.is_null() || game::battle_object_id(enemy) != id {
        return None;
    }
    if id >> 28 != kirby_assist_core::battle_objects::OBJECT_CATEGORY_FIGHTER {
        id = u32::try_from(game::team_owner_id(enemy)).ok()?;
        if id >> 28 != kirby_assist_core::battle_objects::OBJECT_CATEGORY_FIGHTER
            || !game::is_active(id)
        {
            return None;
        }
        enemy = game::module_accessor(id);
        if enemy.is_null() || game::battle_object_id(enemy) != id {
            return None;
        }
    }
    if p.reads.team(enemy) == p.reads.team(p.object) {
        return None;
    }
    Some(p.reads.pos_x(enemy) - p.reads.pos_x(p.object))
}

unsafe fn collect_counter(p: &Pass) -> Option<CounterObservation> {
    let (configured, allowed) = STATE.lock().ok().map_or((None, false), |s| {
        (
            p.policy.counter_config,
            s.presentation
                .settings_menu
                .as_ref()
                .is_some_and(|m| m.counter_held())
                && !p.tech_obs.clatter
                && s.delivery.action_owner.allows(Owner::Counter),
        )
    });
    counter::observe(
        p.reads,
        p.object,
        p.object_id,
        p.fighter_kind,
        configured,
        allowed,
    )
}

// Policy/publication stage: the native reads above are finished. Check the
// session again before updating history, because those reads can re-enter
// hooks. No file loading or JSON parsing belongs in this per-update path.
// The caller holds STATE: nothing below may query the game.
/// Publishes collected facts only after validating session and observation fences.
fn publish_observation(
    state: &mut State,
    p: &Pass,
    c: &Collected,
    publication: &ObservationPublication,
    observation_sequence: u64,
) {
    let Pass { object_id, .. } = *p;
    let tick = publication.tick;
    // Queries belong to the controller sample captured before observation.
    // Never relabel a late result as a newer sample: buttons/ledge priority
    // and native eligibility may have changed while those reads ran.
    // The mapper also refreshes synchronously before selecting its packet.
    if !publication.accepts_at(state, observation_sequence)
        || state.session_route.associated_object != Some(object_id)
    {
        return;
    }
    if state.delivery.evaluated_tick == Some(tick)
        && state.session_route.observed_object == Some(object_id)
    {
        return;
    }
    observe_grab_handoff_clock(state, p, c);
    observe_known_statuses(state, p);
    let now = Instant::now();
    if !state.delivery.raw_connected
        || state
            .delivery
            .raw_seen
            .is_none_or(|seen| now.duration_since(seen) >= CONTROLLER_SAMPLE_LIFETIME)
        || state.delivery.raw_buttons & MAPPER_PLUS != 0
    {
        state.cancel();
        return;
    }
    release_completed_owners(state, p);
    let admission = admit_automatic(state, p, c);
    sample_reactions(state, p, c, &admission);
    sample_trip(state, p, c);
    publish_damage_contexts(state, p, c, tick);
    let policy_tick = sample_tech_and_mash(state, p, tick);
    publish_manual_context(state, p, c);
    sample_ledge(state, p, c, tick);
    if let Some(context) = c.ledge.guard_context {
        let ledge_active = state.combat.ledge_active;
        sample_defensive_guard(state, p, c, &context, ledge_active);
    } else {
        state.survival.autopilot_guarding = false;
        state.survival.guard_output = ControllerOutput::default();
        state.survival.guard_hold = None;
    }
    sample_spacing(state, p, c, tick);
    sample_reflect(state, p, c);
    sample_counter(state, p, c);
    state.delivery.mash_stick = if policy_tick.is_none() {
        None
    } else {
        state
            .delivery
            .policy
            .as_ref()
            .and_then(RawAutoControls::mash_stick)
    };
    state.delivery.request_seen = Some(now);
}

// Release completed reservations before sampling new candidates, so a finished
// tape cannot reject the next legal action or add an unnecessary release frame.
fn release_completed_owners(state: &mut State, p: &Pass) {
    if !state
        .combat
        .rule_engine
        .as_ref()
        .is_some_and(|e| e.committed())
    {
        state.delivery.action_owner.release(Owner::RollRead);
    }
    if state.survival.oos.target().is_none() {
        state.delivery.action_owner.release(Owner::OutOfShield);
    }
    if state
        .combat
        .counter
        .finished(p.tech_obs.assessment.status, p.own.motion_frame)
    {
        state.combat.counter_output = ControllerOutput::default();
        state.delivery.action_owner.release(Owner::Counter);
    }
}

/// A pending grab hand-off tracks the opponent's native clock for as long as it lasts.
fn observe_grab_handoff_clock(state: &mut State, p: &Pass, c: &Collected) {
    let rule_observation = c.rule_observation;
    if state.combat.grab_handoff.pending() {
        let clock_context =
            rule_observation.map_or(p.own.gameplay_context(), |(context, _, _)| context);
        let clock_enemy = rule_observation.and_then(|(_, targets, follow)| {
            follow.or_else(|| {
                targets
                    .iter()
                    .flatten()
                    .next()
                    .map(|t| kirby_assist_core::gameplay::Opponent {
                        id: t.id,
                        status: t.status,
                        motion: Some(kirby_assist_core::gameplay::MotionTiming {
                            kind: t.motion,
                            frame: t.frame,
                            rate: t.rate,
                            remaining: None,
                        }),
                        ..Default::default()
                    })
            })
        });
        state
            .combat
            .grab_handoff
            .observe_enemy_progress(clock_context, clock_enemy);
    }
}

// Reuse facts already read by active analyses. Missing targets are not
// evidence of a new event; a known native status change is. This adds
// no roster pass or native queries and prevents duplicate/stale reads.
/// Feeds cached status transitions into policies without repeating native reads.
fn observe_known_statuses(state: &mut State, p: &Pass) {
    let Pass {
        reads,
        policy: ObservationPolicySnapshot { oos_enabled, .. },
        ..
    } = *p;
    if state.survival.spot_dodge.is_some() || state.combat.rule_engine.is_some() || oos_enabled {
        let known_statuses = reads.known_statuses();
        if let Some(spot) = state.survival.spot_dodge.as_mut() {
            spot.observe_statuses(&known_statuses);
        }
        if let Some(engine) = state.combat.rule_engine.as_mut() {
            engine.observe_statuses(&known_statuses);
        }
    }
}

/// Intent and priority the automatic policies are admitted under for this observation.
/// Admission decisions controlling which automatic policy families may sample.
#[derive(Clone, Copy)]
struct Admission {
    /// Whether automatic behavior is suspended by higher-priority ownership.
    automatic_suspended: bool,
    /// Whether ledge priority preempts other automatic policies.
    ledge_priority: bool,
}

/// Applies session, ownership, context, and configuration gates to automatic tools.
fn admit_automatic(state: &mut State, p: &Pass, c: &Collected) -> Admission {
    let Pass {
        policy:
            ObservationPolicySnapshot {
                automatic_suspended,
                ..
            },
        needs: ObservationNeeds { observe_ledge, .. },
        tech_obs: TechObservation { .. },
        ..
    } = *p;
    let ledge_opponent = c.ledge.opponent;
    // Establish priority before sampling policies: a previously committed
    // general read must not prevent same-observation ledge acquisition.
    // Keep watches fresh so static guard can acknowledge elapsed native
    // frames, but do not acquire/consume another reaction behind a queued R.
    // Reconcile raw cancellation with current native/manual eligibility.
    // A cancelled unshielded response must not add a frame to a legal OOS grab.
    // Continuation uses the committed snapshot. Once a completed owner is
    // released above, new admission must see the current physical intent.
    let admission_suspended = automatic_suspended
        || state.combat.ledge_active
        || state
            .presentation
            .settings_menu
            .as_ref()
            .is_some_and(|m| m.reserves_automatic_modes());
    state
        .delivery
        .action_owner
        .set_automatic_suspended(admission_suspended);
    let receipt_blocked = state.combat.grab_handoff.pending()
        && state.delivery.action_owner.current_owner().is_none();
    let automatic_suspended = automatic_suspended || receipt_blocked;
    let ledge_priority = state.combat.ledge_active
        && observe_ledge
        && state
            .combat
            .ledge
            .as_ref()
            .map_or(ledge_opponent.is_some(), |trap| {
                trap.reserves_response(ledge_opponent)
            });
    state
        .delivery
        .action_owner
        .set_ledge_priority(ledge_priority);
    Admission {
        automatic_suspended,
        ledge_priority,
    }
}

/// The reaction policies in priority order: fair follow-up, incoming-grab
/// defense, its punish, then the OOS/roll-read arbitration.
fn sample_reactions(state: &mut State, p: &Pass, c: &Collected, a: &Admission) {
    sample_fair(state, p, c, a);
    sample_spot_dodge(state, p, c, a);
    sample_spot_punish(state, p, c, a);
    preempt_grab(state, p, c, a);
    // Sample remaining pending grabs once so accepted/failed attempts
    // release before fallback. New reactions precede NEW grabs.
    let shield_fallback_pending = state.survival.oos.shield_up_b_pending();
    let grab_pending = state.survival.oos.target().is_some();
    if grab_pending {
        sample_grab(state, p, c, a);
    }
    // A cancelled shield fallback may have selected a fresh front grab.
    // Apply the same roll priority before either new packet is emitted.
    if shield_fallback_pending
        && !state.survival.oos.shield_up_b_pending()
        && state.survival.oos.automatic_grab_pending()
    {
        // The old fallback ended; the replacement is a new proposal and
        // must compete under current admission priority, not inherit a lock.
        state.delivery.action_owner.release(Owner::OutOfShield);
        preempt_grab(state, p, c, a);
    }
    sample_roll_read(state, p, c, a);
    if !grab_pending {
        sample_grab(state, p, c, a);
    }
}

/// Advances Kirby's fair follow-up policy using admitted hit observations.
fn sample_fair(state: &mut State, p: &Pass, c: &Collected, a: &Admission) {
    let Pass {
        fighter_kind,
        config,
        tech_obs: TechObservation { clatter, .. },
        ..
    } = *p;
    let Collected {
        combat: CombatFacts { fair_context, .. },
        combo_velocity_y,
        ..
    } = *c;
    let Admission {
        automatic_suspended,
        ..
    } = *a;
    let fair_allowed = state.delivery.action_owner.allows(Owner::Fair);
    state.combat.fair_output = kirby_followups::fair(
        &mut state.combat.fair_followup,
        kirby_followups::is_kirby(fighter_kind) && config.kirby_fair1_smash,
        !automatic_suspended && !clatter && fair_allowed,
        fair_context,
        combo_velocity_y,
    );
}

/// An incoming-grab defense is sampled once before new offensive
/// choices. Existing committed owners remain protected by allows().
fn sample_spot_dodge(state: &mut State, p: &Pass, c: &Collected, a: &Admission) {
    let Pass {
        policy:
            ObservationPolicySnapshot {
                grab_dodge_enabled,
                spacing_held,
                counter_held,
                dodge_lookahead,
                analysis_settings,
                ..
            },
        flags: AutomaticFlags {
            capture_link: own_capture_link,
            ..
        },
        tech_obs: TechObservation { clatter, tech, .. },
        ..
    } = *p;
    let spot_observation = c.spot_observation;
    let Admission {
        automatic_suspended,
        ..
    } = *a;
    state.survival.spot_output = if let Some((context, targets)) = spot_observation {
        let allowed = grab_dodge_enabled
            && (!automatic_suspended || spacing_held || counter_held)
            && !clatter
            && !own_capture_link
            && state.delivery.action_owner.allows(Owner::GrabDodge);
        let (_previous_target, output, _current_target) = {
            let State {
                spot_dodge,
                action_owner,
                ..
            } = &mut *state;
            let spot = spot_dodge.get_or_insert_with(Default::default);
            let _previous_target = spot.target();
            let dodge = spot.sample_with_shape(
                allowed,
                context,
                targets,
                dodge_lookahead,
                analysis_settings.value(kirby_assist_core::fighter_tuning::GRAB_DODGE_PADDING, 2.),
                analysis_settings.value(kirby_assist_core::fighter_tuning::GRAB_DODGE_HEIGHT, 8.),
            );

            // Native dodge startup or a cancelled warning releases its
            // defense-only lock before the ordinary follow-up is sampled.
            if spacing_held || counter_held {
                spot.suspend_response();
            }
            if spot.target().is_none() {
                if spot.punish_pending() {
                    action_owner.handoff(Owner::GrabDodge, Owner::OptionRead);
                } else {
                    action_owner.release(Owner::GrabDodge);
                }
            }
            let output = dodge;
            let target = spot.target();
            (_previous_target, output, target)
        };
        if output.requested != 0 && _previous_target.is_none() {
        } else if _previous_target.is_some()
            && context.status == kirby_assist_core::spot_dodge::ESCAPE
        {
        } else if _previous_target.is_some() && output.owned == 0 {
        }
        output
    } else {
        if let Some(spot) = state.survival.spot_dodge.as_mut() {
            spot.cancel_pending();
            if !grab_dodge_enabled || automatic_suspended || clatter || tech {
                spot.suspend_response();
            }
        }
        ControllerOutput::default()
    };
}

/// Advances the spot-dodge punish policy from current target and action facts.
fn sample_spot_punish(state: &mut State, p: &Pass, c: &Collected, a: &Admission) {
    let Pass {
        config,
        policy:
            ObservationPolicySnapshot {
                grab_dodge_enabled,
                dodge_direct_up_b,
                ..
            },
        flags: AutomaticFlags {
            capture_link: own_capture_link,
            ..
        },
        tech_obs: TechObservation { clatter, .. },
        ..
    } = *p;
    let Collected {
        rule_observation,
        dodge_response_ready,
        ..
    } = *c;
    let Admission {
        automatic_suspended,
        ..
    } = *a;
    // A confirmed own dodge releases Down/Guard before a single Up-B plan.
    // Native-confirmed dodge recovery retains the chained response owner;
    // its neutral wait cannot expose manual inputs or a competing punish.
    let punish_allowed = grab_dodge_enabled
        && !automatic_suspended
        && !own_capture_link
        && !clatter
        && !state.survival.oos.grab_delivery_pending()
        && state.delivery.action_owner.allows(Owner::OptionRead);
    if let Some((context, _, follow)) = rule_observation {
        let State {
            spot_dodge,
            settings_menu,
            action_owner,
            spot_output,
            ..
        } = &mut *state;
        if let Some(spot) = spot_dodge.as_mut() {
            let sequence = settings_menu.as_ref().and_then(|m| m.grab_dodge_sequence());
            let context = if dodge_direct_up_b {
                context
            } else {
                GameplayContext {
                    can_act: dodge_response_ready,
                    ..context
                }
            };
            let punish =
                spot.punish_automatic(punish_allowed, sequence, config.assist, context, follow);
            if punish.owned != 0 {
                *spot_output = punish;
            }
            if !spot.punish_pending() && punish.owned == 0 {
                action_owner.release(Owner::OptionRead);
            }
        }
    } else if let Some(spot) = state.survival.spot_dodge.as_mut() {
        spot.suspend_response();
    }
}

// An immediately usable Up-B may replace an unaccepted automatic grab.
// Admission and this handoff share the core selector; cached Grab input
// is cleared before the winning reaction can reach the mapper.
/// Applies higher-priority ownership and safety gates before grab automation.
fn preempt_grab(state: &mut State, p: &Pass, c: &Collected, a: &Admission) {
    let Pass {
        needs: ObservationNeeds {
            file_ledge_timeline,
            ..
        },
        policy: ObservationPolicySnapshot { rules_on, .. },
        tech_obs: TechObservation { clatter, .. },
        ..
    } = *p;
    let rule_observation = c.rule_observation;
    let Admission {
        automatic_suspended,
        ledge_priority,
        ..
    } = *a;
    let prioritize_up_b = state.delivery.action_owner.allows(Owner::RollRead)
        && rules_on
        && !automatic_suspended
        && !clatter
        && !file_ledge_timeline
        && !ledge_priority
        && state.survival.spot_output.owned == 0;
    if prioritize_up_b
        && state.survival.oos.automatic_grab_pending()
        && !state.survival.oos.grab_delivery_pending()
    {
        if let Some((context, targets, follow)) = rule_observation {
            let yielded = {
                let State {
                    rule_engine,
                    settings_menu,
                    oos,
                    action_owner,
                    ..
                } = state;
                if let Some(rules) = settings_menu.as_ref().and_then(|m| m.rule_config()) {
                    let engine = rule_engine.get_or_insert_with(Box::default);
                    engine.preempt_automatic_grab(
                        true,
                        rules,
                        context,
                        &targets,
                        follow,
                        oos,
                        action_owner,
                    )
                } else {
                    false
                }
            };
            if yielded {
                state.survival.oos_output = ControllerOutput::default();
            }
        }
    }
}

/// Samples grab eligibility and handoff state using the current admitted facts.
fn sample_grab(state: &mut State, p: &Pass, c: &Collected, a: &Admission) {
    let Pass {
        config,
        needs: ObservationNeeds {
            file_ledge_timeline,
            ..
        },
        policy:
            ObservationPolicySnapshot {
                oos_enabled,
                self_shielded,
                ..
            },
        flags:
            AutomaticFlags {
                capture_link: own_capture_link,
                scope: automatic_scope,
                limits:
                    AutoGrabLimits {
                        legacy_close: legacy_grab_close,
                        ..
                    },
                ..
            },
        tech_obs: TechObservation { clatter, .. },
        ..
    } = *p;
    let Collected {
        rule_observation,
        oos_context,
        oos_follow,
        ..
    } = *c;
    let Admission {
        automatic_suspended,
        ledge_priority,
        ..
    } = *a;
    let oos_reserved = automatic_suspended
        || state.delivery.action_owner.current_owner() != Some(Owner::OutOfShield)
            && (ledge_priority || file_ledge_timeline);
    let oos_allowed = oos_enabled
        && !own_capture_link
        && (automatic_scope.acquire
            || automatic_scope.follow
            || state.survival.oos.configured_committed()
            || self_shielded
                && matches!(
                    p.tech_obs.assessment.status,
                    kirby_assist_core::native_states::GUARD_ON
                        | kirby_assist_core::native_states::GUARD
                        | kirby_assist_core::native_states::GUARD_DAMAGE
                ))
        && !oos_reserved
        && state.survival.spot_output.owned == 0
        && state.combat.roll_read_output.owned == 0
        && !clatter
        && state.delivery.action_owner.allows(Owner::OutOfShield)
        && !state
            .combat
            .rule_engine
            .as_ref()
            .is_some_and(|r| r.committed());
    state.survival.oos_output = if let Some(context) = oos_context {
        let (lc, targets) = rule_observation
            .map(|(c, t, _)| (c, t))
            .unwrap_or((GameplayContext::default(), [None; 8]));
        let State {
            oos, settings_menu, ..
        } = state;
        let sequences = settings_menu
            .as_ref()
            .map_or(Default::default(), |m| m.automatic_sequences());
        oos.sample_automatic_configured(
            oos_allowed,
            context,
            lc,
            targets,
            oos_follow,
            self_shielded,
            legacy_grab_close,
            Some(f32::from(if self_shielded {
                config.assist.fighter.grab.shield_startup
            } else {
                config.assist.fighter.grab.dash_startup
            })),
            config.assist,
            sequences,
        )
    } else {
        state.survival.oos = Default::default();
        ControllerOutput::default()
    };
    if state.survival.oos.target().is_none() && state.survival.oos_output.owned == 0 {
        state.delivery.action_owner.release(Owner::OutOfShield);
    }
}

/// Advances the roll-read policy from target escape and follow-up observations.
fn sample_roll_read(state: &mut State, p: &Pass, c: &Collected, a: &Admission) {
    let Pass {
        config,
        needs: ObservationNeeds {
            file_ledge_timeline,
            ..
        },
        policy: ObservationPolicySnapshot { rules_on, .. },
        flags: AutomaticFlags {
            capture_link: own_capture_link,
            ..
        },
        tech_obs: TechObservation { clatter, .. },
        ..
    } = *p;
    let Collected {
        rule_observation,
        simple_readiness,
        ..
    } = *c;
    let Admission {
        automatic_suspended,
        ledge_priority,
        ..
    } = *a;
    if !rules_on {
        if automatic_suspended {
            if let Some(e) = state.combat.rule_engine.as_mut() {
                e.cancel();
            }
        } else {
            state.combat.rule_engine = None;
        }
    }
    state.combat.roll_read_output = if let Some((context, targets, follow)) = rule_observation {
        let allowed = rules_on
            && !automatic_suspended
            && !own_capture_link
            && !clatter
            && (state.delivery.action_owner.current_owner() == Some(Owner::RollRead)
                || !file_ledge_timeline && !ledge_priority)
            && state.survival.spot_output.owned == 0
            && !state.survival.oos.grab_delivery_pending()
            && state.delivery.action_owner.allows(Owner::RollRead);
        let state = &mut *state;
        let rules = rules_on
            .then(|| {
                state
                    .presentation
                    .settings_menu
                    .as_ref()
                    .and_then(|m| m.rule_config())
            })
            .flatten();
        kirby_assist_core::reaction_rules::sample_optional_simple(
            &mut state.combat.rule_engine,
            allowed,
            rules,
            config.assist,
            context,
            targets,
            follow,
            simple_readiness,
        )
    } else {
        if let Some(e) = state.combat.rule_engine.as_mut() {
            e.cancel();
        }
        ControllerOutput::default()
    };
}

/// Advances Kirby trip-follow-up state using current target snapshots.
fn sample_trip(state: &mut State, p: &Pass, c: &Collected) {
    let Pass {
        flags: AutomaticFlags { trip_kirby, .. },
        tech_obs: TechObservation { clatter, .. },
        ..
    } = *p;
    let Collected {
        combat: CombatFacts { trip_context, .. },
        ..
    } = *c;
    let trip_allowed = state.delivery.action_owner.allows(Owner::Trip);
    state.combat.trip_output = kirby_followups::trip(
        &mut state.combat.trip_followup,
        trip_kirby,
        !clatter && trip_allowed,
        trip_context,
    );
}

/// Publishes the hitstop SDI/DI contexts and marks this input update as evaluated.
fn publish_damage_contexts(state: &mut State, p: &Pass, c: &Collected, tick: i64) {
    let Pass { object_id, .. } = *p;
    let DamageFacts {
        sdi_context,
        di_context,
        geometry: damage_geometry,
        trajectory: damage_trajectory,
    } = c.damage;
    state.survival.sdi_context = Some(sdi_context);
    state.survival.di_context = di_context;
    state.survival.damage_geometry = damage_geometry;
    state.survival.damage_trajectory = damage_trajectory;
    state.session_route.observed_object = Some(object_id);
    state.delivery.evaluated_tick = Some(tick);
}

/// Mash and tech sampling. Returns the policy tick, absent during hitstop.
///
fn sample_tech_and_mash(state: &mut State, p: &Pass, _tick: i64) -> Option<i64> {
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
            kirby_assist_core::tech_input::DEFAULT_PASSIVE_TRIGGER_FRAME,
            kirby_assist_core::tech_input::DEFAULT_GANON_PASSIVE_TRIGGER_FRAME,
            native_guard,
        );

    policy_tick
}

/// Publishes the current manual-control context and input epoch.
fn publish_manual_context(state: &mut State, p: &Pass, c: &Collected) {
    let Pass {
        own: NativeObservationBasics { stopped, .. },
        tech_obs:
            TechObservation {
                clatter,
                assessment,
                ..
            },
        ..
    } = *p;
    let Collected {
        manual_context,
        posture:
            PostureFacts {
                target: posture_target,
                floor_safe: posture_floor_safe,
            },
        ..
    } = *c;
    // Cap grounded physical inputs during recovery too, preventing a held
    // full stick from buffering a dash as the attack finishes. Damage/air
    // movement and higher-priority mash/tech keep their physical inputs.
    state.combat.ledge_walk_ready = !clatter
        && assessment.situation == kirby_assist_core::native_states::situation::GROUND
        && (0..=kirby_assist_core::native_states::THROW).contains(&assessment.status);

    state.combat.manual_context = Some(manual_context);
    state.combat.posture_target = posture_target;
    state.combat.posture_floor_safe = posture_floor_safe;
    state.combat.turbo_ready =
        !clatter && turbo_movement_allowed(assessment.status, assessment.situation, stopped);
}

/// Ledge, trump and defensive-guard sampling for the observation's own context.
///
fn sample_ledge(state: &mut State, p: &Pass, c: &Collected, tick: i64) {
    let Some((mut context, opponent, edge, spot)) = c.ledge.observation else {
        reset_ledge_outputs(state);
        return;
    };
    state.combat.ledge_walk_motion = state
        .combat
        .ledge_walk_ready
        .then_some((context.position, context.velocity));
    let previewing = state
        .presentation
        .settings_menu
        .as_ref()
        .is_some_and(|m| m.preview_slot().is_some());
    context.can_act = state.combat.turbo_ready;
    sample_trump(state, p, context, edge, tick);
    let held = sample_ledge_response(state, p, &mut context, opponent, spot, previewing, tick);
    sample_ledge_positioning(state, p, &context, opponent, held, previewing, tick);
}

/// Without a ledge observation the ledge/trump/guard policies release their history.
fn reset_ledge_outputs(state: &mut State) {
    state.combat.ledge_output = ControllerOutput::default();
    state.combat.trump_output = ControllerOutput::default();
    state.combat.trump = None; // Clear released Down history without native reads.
    state.combat.trump_seek_tick = None;
}

/// Updates ledge-trump timing from the current ledge and edge observations.
fn sample_trump(
    state: &mut State,
    p: &Pass,
    context: GameplayContext,
    edge: Option<[f32; 2]>,
    tick: i64,
) {
    let Pass {
        needs: ObservationNeeds {
            find_trump_edge, ..
        },
        own: NativeObservationBasics { stopped, .. },
        tech_obs: TechObservation { clatter, .. },
        ..
    } = *p;
    let trump_held = state
        .presentation
        .settings_menu
        .as_ref()
        .is_some_and(|menu| menu.ledge_trump_held());
    if !trump_held {
        state.combat.trump_seek_tick = None;
    } else if find_trump_edge
        && turbo_movement_allowed(context.status, context.situation, stopped)
        && !clatter
    {
        // A failed geometry search must not repeat hundreds of rays
        // on every held-button poll. A new press still searches now.
        state.combat.trump_seek_tick = Some(tick);
    }
    let trump_allowed = state.delivery.action_owner.allows(Owner::Trump);
    state.combat.trump_output = state
        .combat
        .trump
        .get_or_insert_with(LedgeTrump::default)
        .sample(
            trump_allowed,
            tick,
            trump_held,
            GameplayContext {
                gameplay: !clatter,
                ..context
            },
            edge,
        );
}

/// Samples the ledge-trap policy and returns whether it holds the ledge input.
fn sample_ledge_response(
    state: &mut State,
    p: &Pass,
    context: &mut GameplayContext,
    opponent: Option<kirby_assist_core::gameplay::Opponent>,
    spot: Option<kirby_assist_core::ledge_position::LedgeSpot>,
    previewing: bool,
    tick: i64,
) -> bool {
    let Pass {
        config,
        needs: ObservationNeeds { find_trap_edge, .. },
        own: NativeObservationBasics { stopped, .. },
        tech_obs:
            TechObservation {
                clatter,
                assessment,
                ..
            },
        ..
    } = *p;
    let held = state.combat.ledge_active && state.delivery.action_owner.allows(Owner::Ledge);
    // Preparation stays grounded. Continue only a policy-started hop and
    // keep ownership through attack/shield/grab animations; mash/tech keep their existing priority.
    // The policy can preserve ZR during native guard hitstop.
    let grounded = assessment.situation == kirby_assist_core::native_states::situation::GROUND
        && (state.combat.turbo_ready
            || matches!(assessment.status, kirby_assist_core::native_states::status::GUARD_ON..=kirby_assist_core::native_states::status::GUARD_DAMAGE | kirby_assist_core::native_states::status::ATTACK_DASH..=kirby_assist_core::native_states::status::ATTACK_LW4 | kirby_assist_core::native_states::status::CATCH..=kirby_assist_core::native_states::status::CATCH_ATTACK));
    let owned_jump = state
        .combat
        .ledge
        .as_ref()
        .is_some_and(|trap| trap.owns_jump_state(assessment.status));
    let can_control = !stopped && !clatter && (grounded || owned_jump);
    // can_act permits a new grounded action. can_control also covers
    // our ongoing shield/tilt/dash attack/grab, allowing ownership without repeatedly
    // launching actions during recovery. Do not collapse these flags.
    context.held = held;
    context.can_control = can_control;
    if context.situation != kirby_assist_core::native_states::situation::GROUND {
        state.combat.ledge_position = None;
        state.combat.ledge_seek_tick = None;
    }
    if held
        && !previewing
        && context.situation == kirby_assist_core::native_states::situation::GROUND
        && config.assist.auto_position
        && !config.assist.manual_spacing
        && !config.assist.distance_agnostic
    {
        if find_trap_edge && state.combat.turbo_ready && !stopped && !clatter {
            state.combat.ledge_seek_tick = Some(tick);
        }
        state
            .combat
            .ledge_position
            .get_or_insert_with(LedgePosition::default)
            .lock(spot);
        if let Some(spot) = state
            .combat
            .ledge_position
            .as_ref()
            .and_then(LedgePosition::spot)
        {
            state
                .combat
                .ledge
                .get_or_insert_with(LedgeTrap::default)
                .prepare_stance(spot.edge, spot.inward);
        }
    }
    state.combat.ledge_output = {
        let state = &mut *state;
        let before = state.combat.ledge_visits.visit_epoch();
        let output = state
            .combat
            .ledge
            .get_or_insert_with(LedgeTrap::default)
            .sample_with_visits(
                &mut state.combat.ledge_visits,
                config.assist,
                tick,
                *context,
                opponent,
            );
        if state.combat.ledge_visits.visit_epoch() != before {
            // A new ledge visit invalidates the previous approach shield
            // tail, even when our stationary guard clock cannot advance.
            state.survival.guard_hold = None;
            state.survival.autopilot_guarding = false;
        }
        output
    };
    // Completion hands ownership back before the general reaction pass.
    // Keep the final emitted input protected until its frame is delivered.
    let reserve = state.combat.ledge_active
        && state.combat.ledge.as_ref().is_some_and(|trap| {
            trap.needs_response_observation() || state.combat.ledge_output.owned != 0
        });
    state.delivery.action_owner.set_ledge_priority(reserve);
    if !reserve {
        state.delivery.action_owner.release(Owner::Ledge);
    }
    if previewing
        && state
            .combat
            .ledge
            .as_ref()
            .is_some_and(LedgeTrap::manual_after_response)
    {
        if let Some(menu) = state.presentation.settings_menu.as_mut() {
            menu.finish_preview();
        }
    }
    held
}

// Keep observing options during approach. An actionable opponent
// response takes priority immediately; hanging/no-target uses the
// locked, damped preparation controller instead of root chasing.
/// Samples automatic positioning against the observed ledge and opponent.
fn sample_ledge_positioning(
    state: &mut State,
    p: &Pass,
    context: &GameplayContext,
    opponent: Option<kirby_assist_core::gameplay::Opponent>,
    held: bool,
    previewing: bool,
    tick: i64,
) {
    let Pass {
        config,
        tech_obs: TechObservation { clatter, .. },
        ..
    } = *p;
    if held
        && !previewing
        && !state
            .combat
            .ledge
            .as_ref()
            .is_some_and(LedgeTrap::file_timeline_active)
        && !state
            .combat
            .ledge
            .as_ref()
            .is_some_and(LedgeTrap::manual_after_response)
        && !config.assist.manual_spacing
        && !config.assist.distance_agnostic
        && context.situation == kirby_assist_core::native_states::situation::GROUND
        && !clatter
    {
        let preparing = !state
            .combat
            .ledge
            .as_ref()
            .is_some_and(LedgeTrap::owns_roll_navigation)
            && (state.combat.ledge_output.owned == 0
                || state.combat.ledge.as_ref().is_some_and(|trap| {
                    matches!(trap.action_name(), "finished" | "return_to_ledge")
                })
                || opponent.is_some_and(|e| {
                    (CLIFF_CATCH_MOVE..=kirby_assist_core::native_states::status::CLIFF_WAIT)
                        .contains(&e.status)
                }));
        if preparing {
            let movement = state
                .combat
                .ledge_position
                .get_or_insert_with(LedgePosition::default)
                .sample(tick, *context, config.assist);

            if movement.owned != 0 {
                state.combat.ledge_output = movement;
            }
        }
    }
}

/// Advances defensive guard state using admitted threat and action facts.
fn sample_defensive_guard(
    state: &mut State,
    p: &Pass,
    c: &Collected,
    context: &GameplayContext,
    held: bool,
) {
    let Pass {
        reads,
        object_id,
        config,
        policy: ObservationPolicySnapshot {
            analysis_settings, ..
        },
        own: NativeObservationBasics { stopped, .. },
        tech_obs: TechObservation { clatter, .. },
        ..
    } = *p;
    let LedgeFacts {
        guard_ready,
        guard_threat,
        ..
    } = c.ledge;
    // Guard all incoming options while watching/after a response.
    // Committed authored timelines keep their literal controls.
    // Never replace a requested punish input, committed move, capture
    // handback, trump, or a higher-priority mash/tech response.
    let passive_plan = state
        .combat
        .ledge
        .as_ref()
        .is_none_or(|trap| !trap.committed_input_pending());
    let defense_eligible = state
        .delivery
        .action_owner
        .allows_after_release(Owner::Defense, Owner::Ledge)
        && state
            .presentation
            .settings_menu
            .as_ref()
            .is_some_and(|m| m.auto_shield_active(held, config.autopilot_shield))
        && passive_plan
        && context.situation == kirby_assist_core::native_states::situation::GROUND
        && !clatter
        && state.combat.ledge_output.requested == 0
        && state.combat.roll_read_output.owned == 0
        && state.combat.trump_output.owned == 0;
    let guard_eligible = defense_eligible && guard_ready;
    let defensive_guard = state
        .survival
        .guard_hold
        .get_or_insert_with(kirby_assist_core::autopilot_guard::GuardHold::default)
        .sample_when_ready(
            defense_eligible,
            guard_eligible,
            guard_threat,
            kirby_assist_core::autopilot_guard::GuardClock {
                status: context.status,
                motion: context.motion_kind,
                frame: context.motion_frame,
                rate: context.motion_rate,
                stopped,
            },
            analysis_settings.value(kirby_assist_core::fighter_tuning::SHIELD_HOLD, 4.),
            if guard_eligible
                && matches!(
                    context.status,
                    kirby_assist_core::native_states::GUARD_ON
                        | kirby_assist_core::native_states::GUARD
                )
            {
                reads.known_guard_clock(object_id)
            } else {
                None
            },
        );
    state.survival.autopilot_guarding = defensive_guard;
    state.survival.guard_output = if state.survival.autopilot_guarding {
        ControllerOutput {
            consume_trigger: true,
            requested: MAPPER_ZR,
            owned: kirby_assist_core::native_input::ASSIST_BUTTONS
                | kirby_assist_core::native_input::MAPPER_LEFT_STICK_DIRECTIONS
                | kirby_assist_core::native_input::MAPPER_RIGHT_STICK_DIRECTIONS,
            stick: Some([0.0, 0.0]),
            native_short_hop: false,
        }
    } else {
        ControllerOutput::default()
    };
}

///

fn sample_counter(state: &mut State, p: &Pass, c: &Collected) {
    if p.policy.counter_held
        && state.delivery.action_owner.current_owner() == Some(Owner::GrabDodge)
    {
        state.combat.counter_output = ControllerOutput::default();
        return;
    }
    for pose in c.counter_attacker_poses.into_iter().flatten() {
        state.combat.counter.observe_attacker_pose(pose);
    }
    let allowed = state
        .presentation
        .settings_menu
        .as_ref()
        .is_some_and(|m| m.counter_held())
        && state.delivery.action_owner.allows(Owner::Counter)
        && !p.tech_obs.clatter;
    state.combat.counter_output = if let Some((config, context, threat)) = c.counter_observation {
        let output = state
            .combat
            .counter
            .sample(allowed, Some(config), context, threat);
        let aim = c
            .counter_aim_direction
            .map_or(ControllerOutput::NONE, |direction| {
                kirby_assist_core::auto_counter::aim_confirmed(
                    p.fighter_kind,
                    context.animation.status,
                    context.animation.kind,
                    state.combat.counter.confirmed_target().is_some(),
                    direction,
                )
            });
        if aim.owned != 0 {
            aim
        } else {
            output
        }
    } else {
        state.combat.counter.cancel();
        ControllerOutput::default()
    };
}

/// Advances the reflector policy from the copied projectile threat result.
fn sample_reflect(state: &mut State, p: &Pass, c: &Collected) {
    let Pass {
        tech_obs: TechObservation { clatter, .. },
        ..
    } = *p;
    let reflect_observation = c.reflect_observation;
    state.combat.reflect_output = if let Some((configured, context, threat)) = reflect_observation {
        // Preparation happens after existing modes. Never admit two new
        // punish inputs on the same observation, nor steal their receipt.
        let allowed = (!state.combat.ledge_active
            || state.delivery.action_owner.current_owner() == Some(Owner::Reflect))
            && state.delivery.action_owner.allows(Owner::Reflect)
            && !clatter
            && state.survival.oos_output.owned == 0
            && !state.survival.oos.grab_delivery_pending()
            && state.combat.roll_read_output.owned == 0
            && state.survival.spot_output.owned == 0
            && state.combat.trip_output.owned == 0
            && state.combat.fair_output.owned == 0
            && state.combat.trump_output.owned == 0
            && state.combat.counter_output.owned == 0;
        state
            .combat
            .reflector
            .sample(allowed, Some(configured), context, threat)
    } else {
        if !state.combat.reflector.awaiting_receipt() {
            state.combat.reflector.cancel();
        }
        ControllerOutput::default()
    };
}
