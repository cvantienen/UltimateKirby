//! Shared callback state and its session-reset/cancellation rules.
//! Technical: Holds mutable policy/session snapshots shared by callbacks and
//! implements their cancellation and reset semantics.
//! Plain English: This is the runtime's shared memory for the current player
//! session and active helpers.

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

pub(super) struct SessionRouteState {
    /// Match-session generation and lifecycle state.
    pub(super) session: MatchSession,
    // Select a physical controller, then follow its actual mapper slot. Arena
    // participant slots must not be confused with local controller identity.
    /// Selected mapper index for the configured physical controller.
    pub(super) mapping_index: Option<i32>,
    // Human fighter IDs learned from live command callbacks, indexed by mapper
    // slot. No accessor is retained and the mapper never enumerates the roster.
    /// Callback-discovered object IDs and observation times, indexed by mapper slot.
    pub(super) human_routes: [Option<(u32, Instant)>; 8],
    // Roster IDs are discovered only by native callbacks; synchronous mapper
    // refreshes revalidate these IDs instead of enumerating a loading roster.
    /// Copied bounded roster and source observation tick.
    pub(super) ledge_roster: Option<(kirby_assist_core::shared::observations::battle_objects::FightersInGame, i64)>,
    /// Most recently observed native object ID.
    pub(super) observed_object: Option<u32>,
    // Store a game object ID, never an accessor pointer that could become stale.
    /// Revalidated native object ID associated with the controller.
    pub(super) associated_object: Option<u32>,
    // Native kind for the same validated controller/fighter association.
    /// Fighter-kind ID for the validated controller association.
    pub(super) fighter_kind: Option<i32>,
    /// Snapshot of observation fields required for native reads.
    pub(super) observation_setup: kirby_assist_core::shared::observations::observation::ObservationSetup,
    // Native observation order is separate from mapper polling frequency.
    /// Monotonic wrapping fence for accepted observation publication.
    pub(super) observation_sequence: u64,
}

pub(super) struct DeliveryState {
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
    pub(super) grab_handoff: kirby_assist_core::policies::grab_handoff::GrabHandoff,
    // Separate state for side-D-pad consumption and temporary left-stick control.
    /// Optional turbo-button state and repeat timing.
    pub(super) turbo: Option<TurboState>,
    /// Optional dash-pivot timing and input state.
    pub(super) dash_pivot: Option<DashPivotAssist>,
    /// Copied manual movement context from native observations.
    pub(super) manual_context: Option<ManualContext>,
    /// Targeted posture value for the current helper action.
    pub(super) posture_target: Option<f32>,
    /// Tracks directional aliases caused by tilt-side controls.
    pub(super) posture_side_aliases: kirby_assist_core::policies::posture::TiltSideAliases,
    /// Whether the current posture route passed floor-safety checks.
    pub(super) posture_floor_safe: bool,
    // Observation-derived eligibility, not just whether a trigger is held.
    // Turbo/ledge must also respect grounded movement and native busy states.
    /// Observation-derived readiness gate for turbo and ledge movement.
    pub(super) turbo_ready: bool,
    /// Kirby-only follow-up state and controller proposals.
    pub(super) kirby: kirby_followups::Runtime,
    /// Native-observation gate for ledge-walk assistance.
    pub(super) ledge_walk_ready: bool,
    /// Current and target movement vectors for ledge walking.
    pub(super) ledge_walk_motion: Option<([f32; 2], [f32; 2])>,
    /// Active ledge-trap response state.
    pub(super) ledge: kirby_assist_core::policies::ledge_trap::Runtime,
    /// Tracks recent ledge visits for bounded response behavior.
    pub(super) ledge_visits: kirby_assist_core::policies::ledge_trap::LedgeVisits,
    /// Whether a ledge interaction is active in the current observation.
    pub(super) ledge_active: bool,
    /// Projectile-reflector policy state, including receipts.
    pub(super) reflector: kirby_assist_core::fighters::game_and_watch::Runtime,
    /// Counter policy and current controller proposal.
    pub(super) counter: kirby_assist_core::policies::counter::Runtime,
    /// Optional ledge-trump timing and ownership state.
    pub(super) trump: Option<LedgeTrump>,
    /// Current ledge-trump controller proposal.
    pub(super) trump_output: ControllerOutput,
    pub(super) spacing: kirby_assist_core::policies::auto_spacing::Runtime,
    /// Optional reaction-rule engine for configured matchup responses.
    pub(super) reactions: kirby_assist_core::policies::reaction_rules::Runtime,
}

pub(super) struct SurvivalState {
    /// Collision-timed auto-tech scheduler with mapper acknowledgment.
    pub(super) tech_input: Option<TechInput>,
    pub(super) floor_history: kirby_assist_core::shared::survival::tech_prediction::FloorMotionHistory,
    /// Current tech scheduler output before mapper acknowledgment.
    pub(super) tech_output: TechOutput,
    /// SDI state machine for the active victim hitstop.
    pub(super) sdi: Option<SdiState>,
    /// Copied context used by SDI sampling.
    pub(super) sdi_context: Option<SdiContext>,
    /// Automatic DI policy state.
    pub(super) di: Option<kirby_assist_core::shared::survival::auto_di::AutoDi>,
    /// Copied blast-zone and launch context for DI prediction.
    pub(super) di_context: Option<kirby_assist_core::shared::survival::auto_di::Context>,
    /// Copied position and blast bounds for SDI safety without launch physics.
    pub(super) damage_safety: Option<([f32; 2], kirby_assist_core::shared::survival::auto_di::BlastZone)>,
    /// Last calculated damage trajectory for the active hit.
    pub(super) damage_trajectory: Option<kirby_assist_core::shared::survival::auto_di::Trajectory>,
    /// Cached object ID, hitstop time, and copied blast-zone geometry.
    pub(super) damage_geometry: Option<(u32, u64, Option<kirby_assist_core::shared::survival::auto_di::BlastZone>)>,
    /// Out-of-shield response policy state.
    pub(super) oos: kirby_assist_core::policies::out_of_shield::Runtime,
    /// Whether automatic defense currently owns a guard hold.
    pub(super) autopilot_guarding: bool,
    pub(super) guard_output: ControllerOutput,
    /// Persistent guard-hold scheduler for a defended threat.
    pub(super) guard_hold: Option<kirby_assist_core::policies::autopilot_guard::GuardHold>,
    /// Optional spot-dodge policy and target state.
    pub(super) spot_dodge: kirby_assist_core::policies::spot_dodge::Runtime,
}

pub(super) struct PresentationState {
    /// Lazily created menu state for the selected fighter.
    pub(super) settings_menu: Option<settings_menu::SettingsMenu>,
    // UI identity/lifetime survive combat cancellation and respawn. They never
    // authorize an input sequence; fighter_kind retains that separate role.
    /// Fighter kind used for menu identity, independent of input authorization.
    pub(super) menu_fighter_kind: Option<i32>,
    /// Whether menu rendering is in an active battle context.
    pub(super) menu_battle_active: bool,
    // Intro permission is tied to a real local ENTRY object and fresh route,
    // then discarded at GO. Retained CSS roster data cannot reopen the menu.
    /// Validated object ID that can authorize an intro menu.
    pub(super) menu_intro_object: Option<u32>,
}

impl CombatState {
    fn cancel_trump(&mut self) {
        if let Some(tool) = self.trump.as_mut() {
            tool.cancel_pending();
        }
        self.trump_output = ControllerOutput::NONE;
    }
}

impl SurvivalState {
    pub(super) fn clear_guard(&mut self) {
        self.autopilot_guarding = false;
        self.guard_output = ControllerOutput::NONE;
        self.guard_hold = None;
    }
}

impl State {

    /// Track a queued player jump through the mapper release and native startup.
    pub(super) fn observe_manual_jump(&mut self, submitted: bool, mapped: u32) {
        use kirby_assist_core::shared::native_input::{MAPPED_JUMP, MAPPED_JUMP_MINI};
        use kirby_assist_core::shared::observations::gameplay::GameplayContext;
        let held = submitted && mapped & (MAPPED_JUMP | MAPPED_JUMP_MINI) != 0;
        let (Some(object), Some(kind), Some(c)) = (
            self.session_route.associated_object, self.session_route.fighter_kind, self.combat.manual_context,
        ) else {
            self.combat.manual_jump_fence = Default::default();
            return;
        };
        self.combat.manual_jump_fence.sample(object, kind, held, GameplayContext {
            gameplay: true,
            status: c.status,
            situation: c.situation,
            motion_kind: c.motion,
            motion_frame: c.frame,
            motion_rate: c.rate,
            stopped: c.stopped,
            ..Default::default()
        });
    }

    /// Resolve physical holds once per consumer without acquiring or releasing an owner.
    pub(super) fn held_modes(&self) -> kirby_assist_core::shared::controller::mode_rules::HeldModes {
        let menu = self.presentation.settings_menu.as_ref();
        kirby_assist_core::shared::controller::mode_rules::HeldModes::resolve_controller(
            self.combat.ledge.policy().is_some_and(LedgeTrap::committed_input_pending),
            menu.is_some_and(|m| m.counter_held()),
            self.combat.counter.policy().active() || self.combat.counter.output().owned != 0,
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
            && !self.combat.grab_handoff.pending()
            && !self.survival.oos.policy().grab_delivery_pending()
            && self.delivery.action_owner.allows(Owner::Spacing)
    }

    fn lifecycle_modes(&self) -> kirby_assist_core::shared::controller::mode_rules::LifecycleModes {
        let menu = self.presentation.settings_menu.as_ref();
        kirby_assist_core::shared::controller::mode_rules::LifecycleModes {
            spacing_held: menu.is_some_and(|m| m.auto_spacing_held()),
            counter_held: self.held_modes().counter_watch,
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
        for owner in [Owner::Reflect, Owner::Trip, Owner::Fair] {
            self.cancel_rejected_sequence(owner);
        }
        let modes = self.lifecycle_modes();
        if !modes.retain_suspended_counter(self.combat.counter.policy().awaiting_receipt()) {
            self.cancel_rejected_sequence(Owner::Counter);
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
            Owner::RollRead => self.combat.reactions.suspend(),
            Owner::OutOfShield => self.survival.oos.cancel_pending(),
            Owner::OptionRead | Owner::GrabDodge => self.survival.spot_dodge.preempt(false),
            Owner::Trip => self.combat.kirby.cancel_trip(),
            Owner::Fair => self.combat.kirby.cancel_fair(),
            Owner::Trump => self.combat.cancel_trump(),
            Owner::Reflect => self.combat.reflector.cancel(),
            Owner::Counter => self.combat.counter.cancel(),
            Owner::Spacing => self.combat.spacing.suspend_for_manual(),
            Owner::Defense => self.survival.clear_guard(),
            Owner::Safety | Owner::Posture | Owner::Turbo => {}
        }
        self.delivery.action_owner.release(owner);
    }

    /// Cancels pending actions except those owned by the selected priority owner.
    pub(super) fn cancel_non_owner(&mut self, winning_owner: Option<Owner>) {
        let modes = self.lifecycle_modes();
        let cleanup_plan = modes.preemption(winning_owner);
        if winning_owner != Some(Owner::Reflect) {
            self.combat.reflector.cancel();
        }
        if cleanup_plan.keep_counter_aim {
            self.combat.counter.idle_poll(true);
        } else if !cleanup_plan.keep_counter {
            self.combat.counter.cancel();
        } else if winning_owner != Some(Owner::Counter) {
            self.combat.counter.clear_output();
        }
        if winning_owner.is_some_and(|owner| owner != Owner::Turbo) {
            self.combat.turbo = None;
            if let Some(tool) = self.combat.dash_pivot.as_mut() {
                tool.cancel_pending();
            }
        }
        self.combat.kirby.cancel_non_owner(winning_owner);
        if winning_owner != Some(Owner::RollRead) {
            self.combat.reactions.suspend();
        }
        if !cleanup_plan.keep_ledge_defense {
            let preview = self.presentation.settings_menu.as_mut()
                .filter(|menu| menu.preview_slot().is_some());
            if preview.is_some() || self.combat.ledge.output().owned != 0
                || self.combat.ledge.policy().is_some_and(LedgeTrap::committed_input_pending)
            {
                self.combat.ledge.discard_policy();
            }
            if let Some(menu) = preview {
                menu.finish_preview();
            }
            // An idle poll can be waiting for CONT_GUARD_ON. Keep its
            // bounded threat history until a competing action takes over.
            if winning_owner.is_some() {
                self.survival.guard_hold = None;
            }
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
            self.survival.autopilot_guarding = false;
            self.survival.guard_output = ControllerOutput::NONE;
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
        if winning_owner != Some(Owner::Trump) && (winning_owner.is_some() || self.combat.trump_output.owned != 0) {
            self.combat.cancel_trump();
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
                ledge_roster: None,
                observed_object: None,
                associated_object: None,
                fighter_kind: None,
                observation_setup: kirby_assist_core::shared::observations::observation::ObservationSetup::new(),
                observation_sequence: 0,
            },
            delivery: DeliveryState {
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
            combat: CombatState {
                manual_jump_fence: kirby_assist_core::manual_controls::ManualJumpFence::new(),
                grab_handoff: kirby_assist_core::policies::grab_handoff::GrabHandoff::new(),
                turbo: None,
                dash_pivot: None,
                manual_context: None,
                posture_target: None,
                posture_side_aliases: kirby_assist_core::policies::posture::TiltSideAliases::new(),
                posture_floor_safe: false,
                turbo_ready: false,
                kirby: kirby_followups::Runtime::new(),
                ledge_walk_ready: false,
                ledge_walk_motion: None,
                ledge: kirby_assist_core::policies::ledge_trap::Runtime::new(),
                ledge_visits: kirby_assist_core::policies::ledge_trap::LedgeVisits::new(),
                ledge_active: false,
                reflector: kirby_assist_core::fighters::game_and_watch::Runtime::new(),
                counter: kirby_assist_core::policies::counter::Runtime::new(),
                trump: None,
                trump_output: ControllerOutput::NONE,
                spacing: kirby_assist_core::policies::auto_spacing::Runtime::new(),
                reactions: kirby_assist_core::policies::reaction_rules::Runtime::new(),
            },
            survival: SurvivalState {
                tech_input: None,
                floor_history: kirby_assist_core::shared::survival::tech_prediction::FloorMotionHistory::new(),
                tech_output: TechOutput {
                    press: false,
                    owns_guard: false,
                },
                sdi: None,
                sdi_context: None,
                di: None,
                di_context: None,
                damage_safety: None,
                damage_trajectory: None,
                damage_geometry: None,
                oos: kirby_assist_core::policies::out_of_shield::Runtime::new(),
                autopilot_guarding: false,
                guard_output: ControllerOutput::NONE,
                guard_hold: None,
                spot_dodge: kirby_assist_core::policies::spot_dodge::Runtime::new(),
            },
            presentation: PresentationState {
                settings_menu: None,
                menu_fighter_kind: None,
                menu_battle_active: false,
                menu_intro_object: None,
            },
        }
    }
    /// Shared cleanup for menu changes and full cancellation. Preserve reflector
    /// history and prepared reaction storage; callers handle additional resets.
    fn clear_tool_proposals(&mut self) {
        self.delivery.trace.cancel_pending();
        self.combat.reflector.cancel();
        self.combat.counter.cancel();
        // Native facts/settings already being read are no longer current, so the
        // old observation must not publish after the new state takes effect.
        self.session_route.observation_sequence =
            self.session_route.observation_sequence.wrapping_add(1);
        self.delivery.mash_stick = None;
        self.delivery.request_seen = None;
        self.survival.oos.reset();
        self.survival.floor_history = Default::default();
        self.survival.tech_output = TechOutput::default();
        self.combat.posture_target = None;
        self.combat.posture_side_aliases = Default::default();
        self.combat.posture_floor_safe = false;
        self.delivery.action_owner = ActionOwnership::new();

        self.survival.spot_dodge.reset();
        self.combat.reactions.reset();
        self.survival.clear_guard();
        self.combat.ledge.reset();
        self.combat.trump = None;
        self.combat.trump_output = ControllerOutput::default();
        self.combat.spacing.reset();
        self.combat.kirby = kirby_followups::Runtime::new();
        self.combat.turbo = None;
        self.combat.dash_pivot = None;
    }
    // Menu choices replace settings; do not let a previous configuration keep
    // an old punish/movement proposal queued. Navigation alone never calls this.
    /// Clears manual-control overlays and their pending ownership/outputs.
    pub(super) fn cancel_manual_tools(&mut self) {
        self.clear_tool_proposals();
        // Clear the current pulse; the next observation reapplies native state.
        if let Some(tech) = self.survival.tech_input.as_mut() {
            tech.cancel_request();
        }
    }
    /// Reset callback state while reusing the prepared reaction engine allocation.
    pub(super) fn reset_reusing_reactions(&mut self) {
        let mut reactions = std::mem::take(&mut self.combat.reactions);
        reactions.reset();
        *self = Self::new();
        self.combat.reactions = reactions;
    }

    /// Advances match-session state and yields its current publication ticket.
    pub(super) fn update_match(&mut self, ready: bool) -> Option<SessionTicket> {
        let changed = self.session_route.session.update(ready);
        if changed || !ready {
            let session = self.session_route.session;
            let mut settings_menu = self.presentation.settings_menu.take();
            if let Some(settings_menu) = settings_menu.as_mut() {
                settings_menu.invalidate();
            }
            let menu_fighter_kind = self.presentation.menu_fighter_kind;
            let menu_battle_active = self.presentation.menu_battle_active;
            let menu_intro_object = self.presentation.menu_intro_object;
            // Physical mapper selection is discovery, not session ownership.
            // Keep it so a fresh human callback can establish the new session.
            let mapping_index = self.session_route.mapping_index;
            self.reset_reusing_reactions();
            self.session_route.session = session;
            self.presentation.settings_menu = settings_menu;
            self.presentation.menu_fighter_kind = menu_fighter_kind;
            self.presentation.menu_battle_active = menu_battle_active;
            self.presentation.menu_intro_object = menu_intro_object;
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
        self.clear_tool_proposals();
        self.combat.reflector.reset();
        self.combat.counter.reset();

        if let Some(menu) = self.presentation.settings_menu.as_mut() {
            menu.invalidate();
        }
        self.session_route.ledge_roster = None;
        self.session_route.observed_object = None;
        self.session_route.fighter_kind = None;
        self.delivery.evaluated_tick = None;
        self.delivery.evaluated_snapshot = None;
        self.session_route.observation_setup.clear();
        self.delivery.policy = None;
        self.delivery.animation_clock = None;
        self.survival.tech_input = None;
        self.delivery.last_mapped_guard = false;
        self.delivery.last_mapped_stick = None;
        self.delivery.policy_tick = None;
        self.combat.manual_context = None;
        self.delivery.manual_overlay = None;
        self.combat.manual_jump_fence = kirby_assist_core::manual_controls::ManualJumpFence::new();
        self.combat.grab_handoff = Default::default();
        self.combat.turbo_ready = false;
        self.survival.sdi = None;
        self.survival.sdi_context = None;
        self.survival.di = None;
        self.survival.di_context = None;
        self.survival.damage_safety = None;
        self.survival.damage_trajectory = None;
        self.survival.damage_geometry = None;
        self.combat.ledge_walk_ready = false;
        self.combat.ledge_walk_motion = None;
        self.combat.ledge_active = false;
        self.combat.ledge_visits = Default::default();
    }
}

// Expired native observations invalidate the old controller association.
