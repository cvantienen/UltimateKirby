//! Callback admission, reentrancy, identity validation, and setup freshness fences.
use super::*;

/// Reentrancy guard for full fighter observations.
pub(super) static OBSERVING_FIGHTER: AtomicBool = AtomicBool::new(false);

// Native queries can re-enter command hooks. Never recursively sample another
// full observation while the mapper's synchronous refresh is in progress.
/// RAII lease that clears the observation guard when a callback exits.
pub(super) struct FighterObservationGuard;
impl FighterObservationGuard {
    /// Acquires the guard with compare-exchange or returns `None` if occupied.
    pub(super) fn acquire() -> Option<Self> {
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
/// Refreshes the master state for the specified controller, returning the readiness status if available.
/// Represents an observation of a fighter, including its object ID, index, session ticket, fighter kind, and tick timestamp.
/// Immutable identity and callback context captured before native observation begins.
pub(super) struct FighterObservation {
    /// Native battle-object identifier.
    pub(super) object_id: u32,
    /// Selected controller-array index.
    pub(super) index: i32,
    /// Session-generation ticket captured for publication validation.
    pub(super) session_ticket: SessionTicket,
    /// Fighter kind used to resolve fighter-specific policy.
    pub(super) fighter_kind: i32,
    /// Local scheduler tick captured for this observation.
    pub(super) tick: i64,
}

/// Represents a publication of an observation, including the session ticket, index, tick timestamp, and setup sequence.
/// Freshness fence carried from observation setup through state publication.
pub(super) struct ObservationPublication {
    /// Session-generation ticket associated with the observation.
    pub(super) session_ticket: SessionTicket,
    /// Controller index associated with the observation.
    pub(super) index: i32,
    /// Input tick associated with the observation.
    pub(super) tick: i64,
    /// Sequence number captured before native reads.
    pub(super) setup_sequence: u64,
}
/// Provides methods for working with observation publications, including checking if they are current.
impl ObservationPublication {
    /// Checks whether this pass still matches the active session and object.
    pub(super) fn is_current(&self, state: &State) -> bool {
        self.accepts_at(state, self.setup_sequence)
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
/// Refreshes the observation roster if necessary, based on the requested state, active consumer status, and the current publication.
pub(super) unsafe fn refresh_observation_roster(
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
pub(super) fn begin_full_observation(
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
    if native_status == kirby_assist_core::fighters::native_states::status::ENTRY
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
pub(super) unsafe fn admit_fighter_observation(
    object: *mut game::Object,
    discover_roster: bool,
) -> Option<FighterObservation> {
    if !game::object_pointer_aligned(object) {
        return None;
    }
    // The callback owns a live accessor. Reject inactive/recycled identities
    // before dereferencing any ControlModule or other fighter module pointers.
    let object_id = game::battle_object_id(object);
    if object_id >> 28 != kirby_assist_core::shared::observations::battle_objects::OBJECT_CATEGORY_FIGHTER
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
    if !(0..8).contains(&index) {
        return None;
    }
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
/// Statuses with no playable fighter: the observation is cancelled, not sampled.
pub(super) fn out_of_play(status: i32) -> bool {
    matches!(
        status,
        kirby_assist_core::fighters::native_states::status::DEAD
            | kirby_assist_core::fighters::native_states::status::REBIRTH
            | kirby_assist_core::fighters::native_states::status::STANDBY
            | kirby_assist_core::fighters::native_states::status::ENTRY
            ..=kirby_assist_core::fighters::native_states::status::LOSE
    )
}
/// Cancels shared assistance state after a failed/stale observation path.
pub(super) fn cancel_state() {
    if let Ok(mut state) = STATE.lock() {
        state.cancel();
    }
}
