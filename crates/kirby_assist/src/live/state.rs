//! Shared callback state and its session-reset/cancellation rules.

use super::*;

// One session for the configured controller, rather than one global session per
// fighter. `cancel` clears assistance without changing the game's native state.
/// Aggregates menu, session, input, and helper state for callback sharing.
pub(super) struct State {
    pub(super) session_route: SessionRouteState,
    pub(super) delivery: DeliveryState,
    pub(super) combat: CombatState,
    pub(super) survival: SurvivalState,
    pub(super) presentation: PresentationState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct MapperPublication {
    pub(super) observation_sequence: u64,
    pub(super) raw_tick: i64,
    pub(super) object_id: u32,
}

impl MapperPublication {
    pub(super) fn matches_route(self, state: &State, index: i32, ticket: SessionTicket) -> bool {
        let route = &state.session_route;
        route.session.accepts(ticket)
            && route.mapping_index == Some(index)
            && route.associated_object == Some(self.object_id)
            && route.observed_object == Some(self.object_id)
    }

    pub(super) fn is_current(self, state: &State, index: i32, ticket: SessionTicket) -> bool {
        self.matches_route(state, index, ticket)
            && state.session_route.observation_sequence == self.observation_sequence
            && state.delivery.raw_tick == self.raw_tick
    }
}

pub(super) struct SessionRouteState {
    /// Match-session generation and lifecycle state.
    pub(super) session: MatchSession,
    // Select a physical controller, then follow its actual mapper slot. Arena
    // participant slots must not be confused with local controller identity.
    /// Selected mapper index for the configured physical controller.
    pub(super) mapping_index: Option<i32>,
    /// Human fighter IDs and timestamps published by the reader, indexed by mapper slot.
    pub(super) human_routes: [Option<(u32, Instant)>; 8],
    /// Most recently observed native object ID.
    pub(super) observed_object: Option<u32>,
    // Store a game object ID, never an accessor pointer that could become stale.
    /// Revalidated native object ID associated with the controller.
    pub(super) associated_object: Option<u32>,
    // Native kind for the same validated controller/fighter association.
    /// Fighter-kind ID for the validated controller association.
    pub(super) fighter_kind: Option<i32>,
    // Native observation order is separate from mapper polling frequency.
    /// Monotonic wrapping fence for accepted observation publication.
    pub(super) observation_sequence: u64,
}

impl SessionRouteState {
    pub(super) fn current_human(&self, index: i32, now: Instant, lifetime: std::time::Duration) -> Option<u32> {
        let (id, seen) = self.human_routes.get(usize::try_from(index).ok()?).copied().flatten()?;
        (self.mapping_index == Some(index) && self.associated_object == Some(id)
            && now.checked_duration_since(seen)? < lifetime).then_some(id)
    }
}

pub(super) struct InputDelay {
    action_held: bool,
    pending: Option<(u64, f32, i32)>,
    transitioning: Option<(i32, u8)>,
    samples: [u8; 3],
    count: usize,
}

impl InputDelay {
    const fn new() -> Self {
        Self { action_held: false, pending: None, transitioning: None, samples: [0; 3], count: 0 }
    }

    pub(super) fn abort(&mut self) {
        self.pending = None;
        self.transitioning = None;
        self.action_held = true;
    }

    pub(super) fn effective(&self, configured: u8) -> u8 {
        let mut samples = self.samples;
        let recent = &mut samples[3 - self.count..];
        if recent.is_empty() { return configured; }
        recent.sort_unstable();
        // Use the first unambiguous transition. After two, take the lower
        // estimate until the rolling median can reject a single outlier.
        configured.max(recent[(recent.len() - 1) / 2])
    }

    // Only a clean idle edge with the matching native startup measures delivery.
    fn mapped(&mut self, pose: ManualContext, jump: bool, buttons: u32) {
        use kirby_assist_core::fighters::native_states::{situation, status};
        use kirby_assist_core::shared::native_input::*;
        let guard = buttons & (MAPPED_GUARD | MAPPED_GUARD_HOLD) != 0;
        let catch = buttons & MAPPED_CATCH != 0;
        let other = buttons & (MAPPED_ATTACK_HOLD_BITS | MAPPED_SPECIAL) != 0
            || (!jump && buttons & (MAPPED_JUMP | MAPPED_JUMP_MINI) != 0);
        let held = jump || guard || catch || other;
        let edge = held && !self.action_held;
        self.action_held = held;
        if pose.stopped || pose.situation != situation::GROUND || pose.rate != 1.
            || !pose.frame.is_finite() || pose.frame < 0. || pose.motion == 0
            || pose.status != status::WAIT || other
        {
            self.pending = None;
            return;
        }
        let expected = match (jump, guard, catch) {
            (true, false, false) => Some(status::JUMP_SQUAT),
            (false, true, false) => Some(status::GUARD_ON),
            (false, false, true) => Some(status::CATCH),
            _ => None,
        };
        if edge {
            self.pending = if self.pending.is_none() {
                expected.map(|status| (pose.motion, pose.frame, status))
            } else { None };
        } else if self.pending.is_some_and(|(motion, start, status)| motion != pose.motion
            || held && expected != Some(status) || !(0.0..=12.).contains(&(pose.frame - start))) {
            self.pending = None;
        }
    }

    fn elapsed(&self, last: Option<ManualContext>) -> Option<(i32, u8)> {
        let (motion, start, expected) = self.pending?;
        let last = last?;
        let elapsed = last.frame - start;
        (last.status == kirby_assist_core::fighters::native_states::status::WAIT
            && last.motion == motion && (0.0..=12.).contains(&elapsed)).then_some((expected, elapsed.round() as u8))
    }

    pub(super) fn observe(&mut self, pose: ManualContext, previous: Option<ManualContext>) {
        use kirby_assist_core::fighters::native_states::{situation, status};
        let transition = self.transitioning.take();
        if pose.status == status::WAIT { return; }
        let elapsed = transition.or_else(|| self.elapsed(previous));
        self.pending = None;
        let Some((expected, elapsed)) = elapsed else { return };
        if pose.status == expected && pose.situation == situation::GROUND
            && !pose.stopped && (0.0..=1.).contains(&pose.frame)
        {
            self.samples.rotate_left(1);
            self.samples[2] = elapsed;
            self.count = (self.count + 1).min(3);
        }
    }
}

pub(super) struct DeliveryState {
    pub(super) delay: InputDelay,
    pub(super) missed_at: Option<Instant>,
    pub(super) ledge_hint: Option<u32>,
    pub(super) trace: kirby_assist_core::shared::reliability::DecisionTrace<128>,
    pub(super) latency: kirby_assist_core::shared::reliability::Latency,
    // Our mapper-call counter, NOT a verified simulation-frame or HID clock.
    /// Local mapper-call counter, not a simulation-frame clock.
    pub(super) raw_tick: i64,
    /// Wall-clock time of the last physical input sample.
    pub(super) raw_seen: Option<Instant>,
    /// Last raw held-button bitfield from the physical controller.
    pub(super) raw_buttons: u32,
    /// Whether the selected physical controller reported connected.
    pub(super) raw_connected: bool,
    // Option permits lazy construction and a clean reset by assigning None.
    /// Optional raw-button policy state for the selected controller.
    pub(super) policy: Option<RawAutoControls>,
    /// Native animation-progress clock for deduplicating repeated polls.
    pub(super) animation_clock: Option<AnimationClock>,
    /// Last mapped guard state used for edge handling.
    pub(super) last_mapped_guard: bool,
    /// Last mapped left-stick vector for continuity checks.
    pub(super) last_mapped_stick: Option<[f32; 2]>,
    /// Observed animation-progress tick for mash policy.
    pub(super) policy_tick: Option<i64>,
    /// Tracks exclusive action ownership and priority arbitration.
    pub(super) action_owner: ActionOwnership,
    // Cached with the same timestamp as requested; never used after expiry.
    /// Temporary requested stick for mash behavior.
    pub(super) mash_stick: Option<[f32; 2]>,
    /// Wall-clock timestamp associated with the latest request.
    pub(super) request_seen: Option<Instant>,
    // Repeated game queries within one observed mapper update must not advance
    // mash state or issue an extra tech phase.
    /// Mapper tick already evaluated by policies.
    pub(super) evaluated_tick: Option<i64>,
    pub(super) evaluated_snapshot: Option<kirby_assist_core::shared::observations::observation::SnapshotId>,
    /// Optional manual button overlay applied during mapping.
    pub(super) manual_overlay: Option<ManualOverlay>,
}

pub(super) struct CombatState {
    /// Tracks manual jump ownership and startup fencing.
    pub(super) manual_jump_fence: kirby_assist_core::manual_controls::ManualJumpFence,
    /// Tracks native grab-to-follow-up handoff state.
    pub(super) grab_handoff: kirby_assist_core::assistance::grab_handoff::GrabHandoff,
    // Separate state for side-D-pad consumption and temporary left-stick control.
    /// Optional turbo-button state and repeat timing.
    pub(super) turbo: Option<TurboState>,
    /// Optional dash-pivot timing and input state.
    pub(super) dash_pivot: Option<DashPivotAssist>,
    /// Copied manual movement context from native observations.
    pub(super) manual_context: Option<ManualContext>,
    /// Targeted posture value for the current helper action.
    pub(super) posture_target: Option<f32>,
    pub(super) tilt_turn: kirby_assist_core::assistance::posture::TiltTurn,
    /// Tracks directional aliases caused by tilt-side controls.
    pub(super) posture_side_aliases: kirby_assist_core::assistance::posture::TiltSideAliases,
    /// Whether the current posture route passed floor-safety checks.
    pub(super) posture_floor_safe: bool,
    // Observation-derived eligibility, not just whether a trigger is held.
    // Turbo/ledge must also respect grounded movement and native busy states.
    /// Observation-derived readiness gate for turbo and ledge movement.
    pub(super) turbo_ready: bool,
    /// Kirby-only follow-up state and controller proposals.
    pub(super) kirby: kirby_followups::Runtime,
    /// Active ledge-trap response state.
    pub(super) ledge: kirby_assist_core::assistance::ledge_trap::Runtime,
    /// Tracks recent ledge visits for bounded response behavior.
    pub(super) ledge_visits: kirby_assist_core::assistance::ledge_trap::LedgeVisits,
    /// Whether a ledge interaction is active in the current observation.
    pub(super) ledge_active: bool,
    pub(super) trump: LedgeTrump,
    pub(super) spacing: kirby_assist_core::assistance::auto_spacing::Runtime,
    /// Optional reaction-rule engine for configured matchup responses.
    pub(super) reactions: kirby_assist_core::assistance::reaction_rules::Runtime,
}

pub(super) struct SurvivalState {
    /// Collision-timed auto-tech scheduler with mapper acknowledgment.
    pub(super) tech_input: Option<TechInput>,
    /// Current tech scheduler output before mapper acknowledgment.
    pub(super) tech_output: TechOutput,
    /// SDI state machine for the active victim hitstop.
    pub(super) sdi: Option<SdiState>,
    /// Copied context used by SDI sampling.
    pub(super) sdi_context: Option<SdiContext>,
    /// Automatic DI policy state.
    pub(super) di: Option<kirby_assist_core::assistance::survival::auto_di::AutoDi>,
    /// Copied blast-zone and launch context for DI prediction.
    pub(super) di_context: Option<kirby_assist_core::assistance::survival::auto_di::Context>,
    /// Copied position and blast bounds for SDI safety without launch physics.
    pub(super) damage_safety: Option<([f32; 2], kirby_assist_core::assistance::survival::auto_di::BlastZone)>,
    /// Last calculated damage trajectory for the active hit.
    pub(super) damage_trajectory: Option<kirby_assist_core::assistance::survival::auto_di::Trajectory>,
    /// Cached object ID, hitstop time, and copied blast-zone geometry.
    pub(super) damage_geometry: Option<(u32, u64, Option<kirby_assist_core::assistance::survival::auto_di::BlastZone>)>,
    /// Out-of-shield response policy state.
    pub(super) oos: kirby_assist_core::assistance::out_of_shield::Runtime,
    pub(super) counter_history: kirby_assist_core::assistance::autopilot_guard::CounterHistory,
    pub(super) counter_press: bool,
    pub(super) counter_source: Option<u32>,
    pub(super) counter_motion: Option<kirby_assist_core::shared::timing::MotionStamp>,
    pub(super) counter_delivered: bool,
    pub(super) counter_attempt: Option<kirby_assist_core::shared::timing::MotionStamp>,
    pub(super) counter_retried: bool,
    pub(super) guard: kirby_assist_core::assistance::autopilot_guard::Runtime,
    /// Optional spot-dodge policy and target state.
    pub(super) spot_dodge: kirby_assist_core::assistance::spot_dodge::Runtime,
}

#[derive(Default)]
pub(super) struct PresentationState {
    /// Lazily created menu state for the selected fighter.
    pub(super) settings_menu: Option<settings_menu::SettingsMenu>,
    // UI identity/lifetime survive combat cancellation and respawn. They never
    // authorize an input sequence; fighter_kind retains that separate role.
    /// Fighter kind used for menu identity, independent of input authorization.
    pub(super) menu_fighter_kind: Option<i32>,
    /// Whether menu rendering is in an active battle context.
    pub(super) menu_battle_active: bool,
}

impl CombatState {
    const fn new() -> Self {
        Self {
            manual_jump_fence: kirby_assist_core::manual_controls::ManualJumpFence::new(),
            grab_handoff: kirby_assist_core::assistance::grab_handoff::GrabHandoff::new(),
            turbo: None,
            dash_pivot: None,
            manual_context: None,
            posture_target: None,
            tilt_turn: kirby_assist_core::assistance::posture::TiltTurn::new(),
            posture_side_aliases: kirby_assist_core::assistance::posture::TiltSideAliases::new(),
            posture_floor_safe: false,
            turbo_ready: false,
            kirby: kirby_followups::Runtime::new(),
            ledge: kirby_assist_core::assistance::ledge_trap::Runtime::new(),
            ledge_visits: kirby_assist_core::assistance::ledge_trap::LedgeVisits::new(),
            ledge_active: false,
            trump: LedgeTrump::new(),
            spacing: kirby_assist_core::assistance::auto_spacing::Runtime::new(),
            reactions: kirby_assist_core::assistance::reaction_rules::Runtime::new(),
        }
    }
}

impl SurvivalState {
    const fn new() -> Self {
        Self {
            tech_input: None,
            tech_output: TechOutput { press: false, owns_guard: false },
            sdi: None,
            sdi_context: None,
            di: None,
            di_context: None,
            damage_safety: None,
            damage_trajectory: None,
            damage_geometry: None,
            oos: kirby_assist_core::assistance::out_of_shield::Runtime::new(),
            counter_history: kirby_assist_core::assistance::autopilot_guard::CounterHistory::new(),
            counter_press: false,
            counter_source: None,
            counter_motion: None,
            counter_delivered: false,
            counter_attempt: None,
            counter_retried: false,
            guard: kirby_assist_core::assistance::autopilot_guard::Runtime::new(),
            spot_dodge: kirby_assist_core::assistance::spot_dodge::Runtime::new(),
        }
    }
}

impl State {
    /// Retain the receipt on contention and reserve the empty slot until the poll finishes.
    pub(super) fn drain_delivery<'a, T>(
        pending: &'a std::sync::Mutex<Option<T>>,
        state: &std::sync::Mutex<Self>,
        apply: impl FnOnce(&mut Self, T),
    ) -> Option<std::sync::MutexGuard<'a, Option<T>>> {
        let mut slot = pending.try_lock().ok()?;
        if slot.is_some() {
            let mut state = state.try_lock().ok()?;
            apply(&mut state, slot.take()?);
        }
        Some(slot)
    }

    pub(super) fn auto_mash_enabled(&self, startup_default: bool) -> bool {
        self.presentation.settings_menu.as_ref()
            .map_or(startup_default, |menu| menu.auto_mash(startup_default))
    }

    /// Track a queued player jump through the mapper release and native startup.
    pub(super) fn observe_manual_jump(&mut self, submitted: bool, mapped: u32) {
        use kirby_assist_core::shared::native_input::{MAPPED_JUMP, MAPPED_JUMP_MINI};
        use kirby_assist_core::shared::observations::gameplay::GameplayContext;
        let held = submitted && mapped & (MAPPED_JUMP | MAPPED_JUMP_MINI) != 0;
        let (Some(object_id), Some(fighter_kind), Some(context)) = (
            self.session_route.associated_object, self.session_route.fighter_kind, self.combat.manual_context,
        ) else {
            self.combat.manual_jump_fence = Default::default();
            return;
        };
        self.delivery.delay.mapped(context, held, mapped);
        self.combat.manual_jump_fence.sample(object_id, fighter_kind, held, GameplayContext {
            gameplay: true,
            status: context.status,
            situation: context.situation,
            motion_kind: context.motion,
            motion_frame: context.frame,
            motion_rate: context.rate,
            stopped: context.stopped,
            ..Default::default()
        });
    }

    /// Before evaluation, tech and mash outputs still belong to the previous poll.
    /// Only final arbitration can decide whether a recovery jump shares this report.
    pub(super) fn binding_gates(&self, status: Option<i32>) -> (bool, bool) {
        let Some(status) = status.filter(|status| *status >= 0) else { return (true, false) };
        if kirby_assist_core::assistance::controller::action_owner::native_grab_active(status) {
            return (true, false);
        }
        let recovery = kirby_assist_core::assistance::ledge_trap::sequence_interrupted(status);
        let reserved = self.delivery.action_owner.current_owner()
            .is_some_and(|owner| owner != Owner::Spacing);
        (reserved || recovery, recovery)
    }

    /// Resolve physical holds once per consumer without acquiring or releasing an owner.
    pub(super) fn held_modes(&self) -> kirby_assist_core::assistance::controller::mode_rules::HeldModes {
        let menu = self.presentation.settings_menu.as_ref();
        kirby_assist_core::assistance::controller::mode_rules::HeldModes::resolve_controller(
            self.combat.ledge.policy().is_some_and(LedgeTrap::file_timeline_active),
            menu.is_some_and(|m| m.counter_held()),
            menu.is_some_and(|m| m.auto_spacing_held()),
            menu.is_some_and(|m| m.ledge_held),
            menu.and_then(|m| m.preview_slot()).is_some_and(|slot| slot.is_button()),
            menu.is_some_and(|m| m.reserves_automatic_modes()),
        )
    }

    /// New spacing work must yield to reservations and pending native delivery.
    /// Suspension still retains any already-mapped attack's release obligation.
    pub(super) fn spacing_allowed(&self) -> bool {
        let modes = self.held_modes();
        modes.spacing_active && !modes.automatic_suspended
            && !self.combat.manual_jump_fence.pending()
            && !self.combat.grab_handoff.pending()
            && !self.survival.oos.policy().grab_delivery_pending()
            && self.delivery.action_owner.allows(Owner::Spacing)
    }

    fn lifecycle_modes(&self) -> kirby_assist_core::assistance::controller::mode_rules::LifecycleModes {
        let menu = self.presentation.settings_menu.as_ref();
        kirby_assist_core::assistance::controller::mode_rules::LifecycleModes {
            spacing_held: menu.is_some_and(|m| m.auto_spacing_held()),
            grab_dodge_enabled: menu.is_some_and(|m| m.grab_dodge_enabled()),
        }
    }

    /// During a temporary takeover, keep any mapped attack's release obligation.
    pub(super) fn suspend_spacing(&mut self, held: bool) {
        if held {
            self.combat.spacing.suspend_for_manual();
        } else {
            self.combat.spacing.reset();
        }
        self.delivery.action_owner.release(Owner::Spacing);
    }

    /// A cancelled script must release its reservation before other policies sample.
    /// Shield hits, grab startup and reaction edges remain eligible for arbitration.
    pub(super) fn suspend_automatic_punishes(&mut self) {
        for owner in [Owner::Trip, Owner::Fair] {
            if !self.delivery.action_owner.protected(owner) {
                self.cancel_rejected_sequence(owner);
            }
        }
    }

    /// Discard a rejected script together with its ownership reservation.
    pub(super) fn cancel_rejected_sequence(&mut self, owner: Owner) {
        match owner {
            Owner::Ledge => {
                self.combat.ledge.reset();
                if let Some(menu) = self.presentation.settings_menu.as_mut() {
                    menu.finish_preview();
                }
            }
            Owner::AutoReact => self.combat.reactions.suspend(),
            Owner::OutOfShield => self.survival.oos.cancel_pending(),
            Owner::OptionRead | Owner::GrabDodge => self.survival.spot_dodge.preempt(false),
            Owner::Trip => self.combat.kirby.cancel_trip(),
            Owner::Fair => self.combat.kirby.cancel_fair(),
            Owner::Trump => self.combat.trump.cancel_pending(),
            Owner::Spacing => self.combat.spacing.suspend_for_manual(),
            Owner::Defense => self.survival.guard.reset(),
            Owner::Safety | Owner::Posture | Owner::Turbo | Owner::Counter => {}
        }
        self.delivery.action_owner.release(owner);
    }

    /// Cancels pending actions except those owned by the selected priority owner.
    pub(super) fn cancel_non_owner(&mut self, winning_owner: Option<Owner>) {
        let modes = self.lifecycle_modes();
        let cleanup_plan = modes.preemption(winning_owner);
        if !cleanup_plan.keep_posture {
            self.combat.tilt_turn = Default::default();
        }
        if !cleanup_plan.keep_turbo {
            self.combat.turbo = None;
            if let Some(tool) = self.combat.dash_pivot.as_mut() {
                tool.cancel_pending();
            }
        }
        self.combat.kirby.cancel_non_owner(winning_owner);
        if !cleanup_plan.keep_reaction {
            self.combat.reactions.suspend();
        }
        if !cleanup_plan.keep_ledge_defense {
            let preview = self.presentation.settings_menu.as_mut()
                .filter(|menu| menu.preview_slot().is_some());
            if preview.is_some() || self.combat.ledge.output().owned != 0
                || self.combat.ledge.policy().is_some_and(LedgeTrap::file_timeline_active)
            {
                self.combat.ledge.discard_policy();
            }
            if let Some(menu) = preview {
                menu.finish_preview();
            }
        }
        if !cleanup_plan.keep_guard_history {
            self.survival.guard.reset();
        }
        if !cleanup_plan.keep_out_of_shield
            && (self.survival.oos.output().owned != 0 || self.survival.oos.policy().target().is_some())
        {
            self.survival.oos.cancel_pending();
        }
        // A compatible watch can retain timing, never a losing controller packet.
        if winning_owner != Some(Owner::OutOfShield) {
            self.survival.oos.clear_output();
        }
        if winning_owner != Some(Owner::Ledge) {
            self.combat.ledge.clear_output();
        }
        if winning_owner != Some(Owner::Defense) {
            self.survival.guard.clear_output();
        }
        if !cleanup_plan.keep_dodge_response {
            self.survival.spot_dodge.preempt(cleanup_plan.keep_dodge_defense);
            if winning_owner != Some(Owner::GrabDodge) {
                self.survival.spot_dodge.clear_output();
            }
        }
        if !cleanup_plan.keep_spacing {
            self.suspend_spacing(modes.spacing_held);
        }
        // A viable trump pauses without a packet during native stop.
        // A competing winner still cancels it immediately.
        if !cleanup_plan.keep_trump && (winning_owner.is_some() || self.combat.trump.output().owned != 0) {
            self.combat.trump.cancel_pending();
        }
    }
    // `const fn` allows the global Mutex to be initialized before startup.
    // Options begin as None; get_or_insert_with in the callbacks constructs
    // each helper only when first needed. No game pointer is created here.
    /// Constructs empty callback state with initialized policy primitives.
    pub(super) const fn new() -> Self {
        Self {
            session_route: SessionRouteState {
                session: MatchSession::new(),
                mapping_index: None,
                human_routes: [None; 8],
                observed_object: None,
                associated_object: None,
                fighter_kind: None,
                observation_sequence: 0,
            },
            delivery: DeliveryState {
                delay: InputDelay::new(),
                missed_at: None,
                ledge_hint: None,
                trace: kirby_assist_core::shared::reliability::DecisionTrace::new(),
                latency: kirby_assist_core::shared::reliability::Latency { samples: 0, total_us: 0, maximum_us: 0, over_250_us: 0, over_750_us: 0 },
                raw_tick: 0,
                raw_seen: None,
                raw_buttons: 0,
                raw_connected: false,
                policy: None,
                animation_clock: None,
                last_mapped_guard: false,
                last_mapped_stick: None,
                policy_tick: None,
                action_owner: ActionOwnership::new(),
                mash_stick: None,
                request_seen: None,
                evaluated_tick: None,
                evaluated_snapshot: None,
                manual_overlay: None,
            },
            combat: CombatState::new(),
            survival: SurvivalState::new(),
            presentation: PresentationState {
                settings_menu: None,
                menu_fighter_kind: None,
                menu_battle_active: false,
            },
        }
    }
    fn invalidate_proposals(&mut self) {
        self.delivery.trace.cancel_pending();
        // Native facts/settings already being read are no longer current, so the
        // old observation must not publish after the new state takes effect.
        self.session_route.observation_sequence = self.session_route.observation_sequence.wrapping_add(1);
        self.delivery.mash_stick = None;
        self.delivery.request_seen = None;
        self.delivery.action_owner = ActionOwnership::new();
    }

    fn cancel_tool_proposals(&mut self) {
        self.invalidate_proposals();
        self.combat.posture_target = None;
        self.combat.posture_floor_safe = false;
        self.combat.tilt_turn = Default::default();
        self.combat.posture_side_aliases = Default::default();
        self.combat.turbo = None;
        self.combat.dash_pivot = None;
        self.combat.ledge.reset();
        self.survival.guard.reset();
        self.survival.counter_press = false;
        self.survival.tech_output = TechOutput::default();
        if let Some(tech) = self.survival.tech_input.as_mut() {
            tech.cancel_request();
        }
    }

    /// Changing poses cannot produce a report. Only the adjacent publication
    /// for this fighter can identify a pending idle action or neutral tilt turn.
    pub(super) fn verified_transition(
        &self, sample: &kirby_assist_core::bridge::api::Baseline, object: u32, tilt: bool,
    ) -> Option<i32> {
        use kirby_assist_core::fighters::native_states::{situation, status};
        let last = self.delivery.evaluated_snapshot?;
        if sample.local != object || !last.same_session(sample.identity())
            || last.update.wrapping_add(1) != sample.update
            || Some(sample.kind) != self.session_route.fighter_kind
            || sample.situation != situation::GROUND || sample.stopped != 0 || sample.captured != 0
            || sample.changing != 1 || sample.has_next != 1
        {
            return None;
        }
        let next = sample.next_status;
        let measuring = sample.status == status::WAIT
            && self.delivery.delay.pending.is_some_and(|(_, _, expected)| expected == next);
        let turning = tilt && matches!(next, status::TURN | status::SQUAT_RV)
            && matches!(sample.status, status::WAIT..=status::WALK_BRAKE
                | status::TURN | status::SQUAT..=status::SQUAT_RV);
        (measuring || turning).then_some(next)
    }

    /// Bridge one verified transition with a turn gesture or a matching delay
    /// measurement. The next stable pose must confirm startup before we learn.
    pub(super) fn interrupt_transition(&mut self, next: Option<i32>) {
        use kirby_assist_core::fighters::native_states::status;
        let turn = next.filter(|s| matches!(*s, status::TURN | status::SQUAT_RV))
            .map(|_| std::mem::take(&mut self.combat.tilt_turn));
        let transition = self.delivery.delay.elapsed(self.combat.manual_context)
            .filter(|&(status, _)| Some(status) == next && self.delivery.missed_at.is_none());
        self.miss_snapshot();
        self.delivery.delay.transitioning = transition;
        if let Some(turn) = turn {
            self.combat.tilt_turn = turn;
        }
    }

    pub(super) fn interrupt_if_pending(&mut self, pending: &std::sync::atomic::AtomicBool) {
        if pending.swap(false, std::sync::atomic::Ordering::AcqRel) {
            self.miss_snapshot();
        }
    }

    pub(super) fn miss_snapshot(&mut self) {
        if self.delivery.missed_at.is_some() {
            // Forget tracking, not the high-water mark used to reject old snapshots.
            let last = self.delivery.evaluated_snapshot;
            self.cancel();
            self.delivery.evaluated_snapshot = last;
            return;
        }
        self.delivery.missed_at = Some(self.delivery.request_seen.unwrap_or_else(Instant::now));
        self.delivery.ledge_hint = self.combat.ledge.policy().and_then(LedgeTrap::target);
        self.interrupt_report();
    }

    /// A passthrough poll breaks playback continuity, not the fighter session.
    /// Keep event memory, mapped grab fences, spacing releases and tech lockout.
    pub(super) fn interrupt_report(&mut self) {
        self.delivery.delay.abort();
        self.cancel_tool_proposals();
        self.delivery.manual_overlay = None;
        self.delivery.last_mapped_stick = None;
        if let Some(policy) = self.delivery.policy.as_mut() {
            policy.pause_inputs();
        }
        self.combat.manual_context = None;
        self.combat.turbo_ready = false;
        self.combat.trump.cancel_pending();
        self.combat.spacing.suspend_for_manual();
        self.combat.kirby.cancel_trip();
        self.combat.kirby.cancel_fair();
        self.combat.reactions.suspend();
        if let Some(menu) = self.presentation.settings_menu.as_mut().filter(|m| m.preview_slot().is_some()) {
            menu.finish_preview();
        }
        self.survival.oos.suspend_automatic();
        self.survival.spot_dodge.suspend_automatic(false);
        self.survival.sdi_context = None;
        self.survival.di_context = None;
        self.survival.damage_safety = None;
        self.survival.damage_trajectory = None;
    }

    /// Menu edits invalidate proposals while retaining native observations and history.
    pub(super) fn cancel_manual_tools(&mut self) {
        self.cancel_tool_proposals();
        self.survival.oos.reset();
        self.survival.spot_dodge.reset();
        self.combat.reactions.reset();
        self.combat.trump = LedgeTrump::new();
        self.combat.spacing.reset();
        self.combat.kirby = kirby_followups::Runtime::new();
    }
    /// The menu and session identity outlive gameplay. Keep the preallocated rule engine.
    pub(super) fn reset_reusing_reactions(&mut self) {
        let mut reactions = std::mem::take(&mut self.combat.reactions);
        reactions.reset();
        let presentation = std::mem::take(&mut self.presentation);
        let session = self.session_route.session;
        *self = Self::new();
        self.combat.reactions = reactions;
        self.presentation = presentation;
        self.session_route.session = session;
    }

    /// Advances match-session state and yields its current publication ticket.
    pub(super) fn update_match(&mut self, ready: bool) -> Option<SessionTicket> {
        let changed = self.session_route.session.update(ready);
        if changed || !ready {
            if let Some(menu) = self.presentation.settings_menu.as_mut() {
                menu.invalidate();
            }
            // Physical mapper selection is discovery, not session ownership.
            // Keep it so a fresh human callback can establish the new session.
            let mapping_index = self.session_route.mapping_index;
            self.reset_reusing_reactions();
            self.session_route.mapping_index = mapping_index;
        }
        self.session_route.session.ticket()
    }
    pub(super) fn publish_reader_route(
        &mut self,
        index: i32,
        ticket: SessionTicket,
        object: u32,
        kind: i32,
        now: Instant,
    ) -> bool {
        if kind < 0 || !(0..8).contains(&index) || !self.session_route.session.accepts(ticket) {
            return false;
        }
        if self.session_route.mapping_index != Some(index)
            || self.session_route.associated_object.is_some_and(|previous| previous != object)
            || self.session_route.fighter_kind.is_some_and(|previous| previous != kind)
        {
            self.cancel();
        }
        self.session_route.mapping_index = Some(index);
        self.session_route.associated_object = Some(object);
        self.session_route.fighter_kind = Some(kind);
        self.presentation.menu_fighter_kind = Some(kind);
        self.session_route.human_routes[index as usize] = Some((object, now));
        true
    }

    // Use for actual cancellation/reassignment. Hitstop does not cancel the
    // session; its next native observation decides whether pulsing continues.
    /// Cancels all pending tool proposals and resets transient assistance state.
    pub(super) fn cancel(&mut self) {
        self.invalidate_proposals();
        let mut reactions = std::mem::take(&mut self.combat.reactions);
        reactions.reset();
        self.combat = CombatState { reactions, ..CombatState::new() };
        self.survival = SurvivalState::new();

        if let Some(menu) = self.presentation.settings_menu.as_mut() {
            menu.invalidate();
        }
        self.session_route.observed_object = None;
        self.session_route.fighter_kind = None;
        self.delivery.evaluated_tick = None;
        self.delivery.evaluated_snapshot = None;
        self.delivery.missed_at = None;
        self.delivery.ledge_hint = None;
        self.delivery.delay = InputDelay::new();
        self.delivery.policy = None;
        self.delivery.animation_clock = None;
        self.delivery.last_mapped_guard = false;
        self.delivery.last_mapped_stick = None;
        self.delivery.policy_tick = None;
        self.delivery.manual_overlay = None;
    }
}

// Expired native observations invalidate the old controller association.
