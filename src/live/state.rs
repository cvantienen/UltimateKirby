//! Shared callback state and its session-reset/cancellation rules.
//! Technical: Holds mutable policy/session snapshots shared by callbacks and
//! implements their cancellation and reset semantics.
//! Plain English: This is the runtime's shared memory for the current player
//! session and active helpers.

use super::*;
use kirby_assist_core::fighters::kirby::FairFollowup;
use kirby_assist_core::fighters::kirby::TripFollowup;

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
    /// Mapper tick associated with the latest policy evaluation.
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
    // Last game-visible buttons, distinct from the restored physical memory.
    // This tells the tech pulser whether it must release ZR before re-pressing.
    /// Last mapped button bitfield observed by the game.
    pub(super) last_output_buttons: u32,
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
    /// Posture helper state for configured crouch/tilt behavior.
    pub(super) posture: Option<kirby_assist_core::policies::posture::Posture>,
    /// Targeted posture value for the current helper action.
    pub(super) posture_target: Option<f32>,
    /// Whether the posture helper currently consumes down input.
    pub(super) posture_down: bool,
    /// Tracks directional aliases caused by tilt-side controls.
    pub(super) posture_side_aliases: kirby_assist_core::policies::posture::TiltSideAliases,
    /// Whether the current posture route passed floor-safety checks.
    pub(super) posture_floor_safe: bool,
    // Observation-derived eligibility, not just whether a trigger is held.
    // Turbo/ledge must also respect grounded movement and native busy states.
    /// Observation-derived readiness gate for turbo and ledge movement.
    pub(super) turbo_ready: bool,
    /// Kirby forward-air follow-up policy state.
    pub(super) fair_followup: Option<FairFollowup>,
    /// Current forward-air follow-up controller proposal.
    pub(super) fair_output: ControllerOutput,
    /// Kirby trip follow-up policy state.
    pub(super) trip_followup: Option<TripFollowup>,
    /// Current trip follow-up controller proposal.
    pub(super) trip_output: ControllerOutput,
    /// Native-observation gate for ledge-walk assistance.
    pub(super) ledge_walk_ready: bool,
    /// Current and target movement vectors for ledge walking.
    pub(super) ledge_walk_motion: Option<([f32; 2], [f32; 2])>,
    /// Active ledge-trap response state.
    pub(super) ledge: Option<LedgeTrap>,
    /// Tracks recent ledge visits for bounded response behavior.
    pub(super) ledge_visits: kirby_assist_core::policies::ledge_trap::LedgeVisits,
    /// Whether a ledge interaction is active in the current observation.
    pub(super) ledge_active: bool,
    /// Mapper tick of the last ledge-edge search.
    pub(super) ledge_seek_tick: Option<i64>,
    /// Mapper tick of the last trump-edge search.
    pub(super) trump_seek_tick: Option<i64>,
    /// Last copied ground-ledge position and approach facts.
    pub(super) ledge_position: Option<LedgePosition>,
    /// Current ledge controller proposal.
    pub(super) ledge_output: ControllerOutput,
    /// Projectile-reflector policy state, including receipts.
    pub(super) reflector: kirby_assist_core::fighters::game_and_watch::Reflector,
    /// Current reflector controller proposal.
    pub(super) reflect_output: ControllerOutput,
    /// Counter policy and current controller proposal.
    pub(super) counter: kirby_assist_core::fighters::auto_counter::Counter,
    pub(super) counter_output: ControllerOutput,
    /// Optional ledge-trump timing and ownership state.
    pub(super) trump: Option<LedgeTrump>,
    /// Current ledge-trump controller proposal.
    pub(super) trump_output: ControllerOutput,
    pub(super) spacing: Option<kirby_assist_core::policies::auto_spacing::Spacing>,
    pub(super) spacing_output: kirby_assist_core::policies::auto_spacing::Output,
    /// Optional reaction-rule engine for configured matchup responses.
    pub(super) rule_engine: Option<Box<kirby_assist_core::policies::reaction_rules::Engine>>,
    /// Current roll-read controller proposal.
    pub(super) roll_read_output: ControllerOutput,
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
    pub(super) di: Option<kirby_assist_core::shared::survival::auto_di::AutoDi>,
    /// Copied blast-zone and launch context for DI prediction.
    pub(super) di_context: Option<kirby_assist_core::shared::survival::auto_di::Context>,
    /// Last calculated damage trajectory for the active hit.
    pub(super) damage_trajectory: Option<kirby_assist_core::shared::survival::auto_di::Trajectory>,
    /// Cached object ID, hitstop time, and copied blast-zone geometry.
    pub(super) damage_geometry: Option<(u32, u64, Option<kirby_assist_core::shared::survival::auto_di::BlastZone>)>,
    /// Out-of-shield response policy state.
    pub(super) oos: kirby_assist_core::policies::out_of_shield::OutOfShield,
    /// Current out-of-shield controller proposal.
    pub(super) oos_output: ControllerOutput,
    /// Whether automatic defense currently owns a guard hold.
    pub(super) autopilot_guarding: bool,
    pub(super) guard_output: ControllerOutput,
    /// Persistent guard-hold scheduler for a defended threat.
    pub(super) guard_hold: Option<kirby_assist_core::policies::autopilot_guard::GuardHold>,
    /// Optional spot-dodge policy and target state.
    pub(super) spot_dodge: Option<kirby_assist_core::policies::spot_dodge::SpotDodge>,
    /// Current spot-dodge controller proposal.
    pub(super) spot_output: ControllerOutput,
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

impl State {
    /// Discards old Training captures without submitting unfinished reports.

    /// Keep edge histories while discarding automatic plans under ledge priority.
    pub(super) fn suspend_automatic_punishes(&mut self) {
        self.combat.reflector.cancel();
        self.combat.reflect_output = ControllerOutput::default();
        if !self
            .presentation
            .settings_menu
            .as_ref()
            .is_some_and(|m| m.counter_held())
            && !self.combat.counter.awaiting_receipt()
        {
            self.combat.counter.cancel();
            self.combat.counter_output = ControllerOutput::default();
        }
        if let Some(engine) = self.combat.rule_engine.as_mut() {
            engine.cancel();
        }
        self.combat.roll_read_output = ControllerOutput::default();
        self.survival.oos.suspend_automatic();
        self.survival.oos_output = ControllerOutput::default();
        let held_mode_dodge =
            self.presentation.settings_menu.as_ref().is_some_and(|m| {
                (m.auto_spacing_held() || m.counter_held()) && m.grab_dodge_enabled()
            });
        if let Some(spot) = self.survival.spot_dodge.as_mut() {
            if !held_mode_dodge {
                spot.cancel_pending();
            }
            spot.suspend_response();
        }
        if !held_mode_dodge {
            self.survival.spot_output = ControllerOutput::default();
        }
        if let Some(tool) = self.combat.trip_followup.as_mut() {
            tool.cancel_pending();
        }
        if let Some(tool) = self.combat.fair_followup.as_mut() {
            tool.cancel_pending();
        }
        self.combat.trip_output = ControllerOutput::default();
        self.combat.fair_output = ControllerOutput::default();
    }
    /// Cancels pending actions except those owned by the selected priority owner.
    pub(super) fn cancel_non_owner(&mut self, keep: Option<Owner>) {
        if keep != Some(Owner::Reflect) {
            self.combat.reflector.cancel();
            self.combat.reflect_output = ControllerOutput::default();
        }
        if keep != Some(Owner::Counter)
            && !(keep == Some(Owner::GrabDodge)
                && self
                    .presentation
                    .settings_menu
                    .as_ref()
                    .is_some_and(|m| m.counter_held()))
        {
            self.combat.counter.cancel();
            self.combat.counter_output = ControllerOutput::default();
        }
        if keep.is_some_and(|owner| owner != Owner::Turbo) {
            self.combat.turbo = None;
            if let Some(tool) = self.combat.dash_pivot.as_mut() {
                tool.cancel_pending();
            }
        }
        if keep != Some(Owner::Trip) {
            if self.combat.trip_output.owned != 0 {
                if let Some(tool) = self.combat.trip_followup.as_mut() {
                    tool.cancel_pending();
                }
            }
            self.combat.trip_output = ControllerOutput::default();
        }
        if keep != Some(Owner::Fair) {
            if self.combat.fair_output.owned != 0 {
                if let Some(tool) = self.combat.fair_followup.as_mut() {
                    tool.cancel_pending();
                }
            }
            self.combat.fair_output = ControllerOutput::default();
        }
        if keep != Some(Owner::RollRead) {
            if let Some(rules) = self.combat.rule_engine.as_mut() {
                rules.cancel();
            }
            self.combat.roll_read_output = ControllerOutput::default();
        }
        let spacing_defense = keep == Some(Owner::Spacing)
            && self.presentation.settings_menu.as_ref().is_some_and(|m| m.auto_spacing_held());
        if !matches!(keep, Some(Owner::Ledge | Owner::Defense)) && !spacing_defense {
            // A preempted test is cancelled, never rearmed on the next mapper poll.
            if self
                .presentation
                .settings_menu
                .as_ref()
                .is_some_and(|m| m.preview_slot().is_some())
            {
                if let Some(menu) = self.presentation.settings_menu.as_mut() {
                    menu.finish_preview();
                }
                self.combat.ledge = None;
            }
            if self.combat.ledge_output.owned != 0
                || self
                    .combat
                    .ledge
                    .as_ref()
                    .is_some_and(LedgeTrap::needs_response_observation)
            {
                self.combat.ledge = None;
            }
            self.combat.ledge_output = ControllerOutput::default();
            self.survival.autopilot_guarding = false;
            self.survival.guard_output = ControllerOutput::default();
            self.survival.guard_hold = None;
        }
        if keep != Some(Owner::OutOfShield)
            && !spacing_defense
            && (self.survival.oos_output.owned != 0 || self.survival.oos.target().is_some())
        {
            self.survival.oos.cancel_pending();
            self.survival.oos_output = ControllerOutput::default();
        }
        let held_mode_dodge = matches!(keep, Some(Owner::Spacing | Owner::Counter))
            && self
                .presentation
                .settings_menu
                .as_ref()
                .is_some_and(|m| m.grab_dodge_enabled());
        if keep != Some(Owner::OptionRead) {
            if let Some(spot) = self.survival.spot_dodge.as_mut() {
                if keep != Some(Owner::GrabDodge) && !held_mode_dodge {
                    spot.cancel_pending();
                }
                if self.survival.spot_output.owned != 0 || spot.punish_pending() {
                    spot.cancel_response();
                }
            }
            if keep != Some(Owner::GrabDodge) && !held_mode_dodge {
                self.survival.spot_output = ControllerOutput::default();
            }
        }
        if keep != Some(Owner::Spacing)
            && !(keep == Some(Owner::GrabDodge)
                && self
                    .presentation
                    .settings_menu
                    .as_ref()
                    .is_some_and(|m| m.auto_spacing_held()))
        {
            self.combat.spacing = None;
            self.combat.spacing_output = Default::default();
        }
        if keep != Some(Owner::Trump) {
            if let Some(tool) = self.combat.trump.as_mut() {
                tool.cancel_pending();
            }
            self.combat.trump_output = ControllerOutput::default();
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
                last_output_buttons: 0,
                manual_overlay: None,
            },
            combat: CombatState {
                manual_jump_fence: kirby_assist_core::manual_controls::ManualJumpFence::new(),
                grab_handoff: kirby_assist_core::policies::grab_handoff::GrabHandoff::new(),
                turbo: None,
                dash_pivot: None,
                manual_context: None,
                posture: None,
                posture_target: None,
                posture_down: false,
                posture_side_aliases: kirby_assist_core::policies::posture::TiltSideAliases::new(),
                posture_floor_safe: false,
                turbo_ready: false,
                fair_followup: None,
                fair_output: ControllerOutput::NONE,
                trip_followup: None,
                trip_output: ControllerOutput::NONE,
                ledge_walk_ready: false,
                ledge_walk_motion: None,
                ledge: None,
                ledge_visits: kirby_assist_core::policies::ledge_trap::LedgeVisits::new(),
                ledge_active: false,
                ledge_seek_tick: None,
                trump_seek_tick: None,
                ledge_position: None,
                ledge_output: ControllerOutput::NONE,
                reflector: kirby_assist_core::fighters::game_and_watch::Reflector::new(),
                reflect_output: ControllerOutput::NONE,
                counter: kirby_assist_core::fighters::auto_counter::Counter::new(),
                counter_output: ControllerOutput::NONE,
                trump: None,
                trump_output: ControllerOutput::NONE,
                spacing: None,
                spacing_output: kirby_assist_core::policies::auto_spacing::Output {
                    controller: ControllerOutput::NONE,
                    right_stick: [0.; 2],
                    attack: false,
                },
                rule_engine: None,
                roll_read_output: ControllerOutput::NONE,
            },
            survival: SurvivalState {
                tech_input: None,
                tech_output: TechOutput {
                    press: false,
                    owns_guard: false,
                },
                sdi: None,
                sdi_context: None,
                di: None,
                di_context: None,
                damage_trajectory: None,
                damage_geometry: None,
                oos: kirby_assist_core::policies::out_of_shield::OutOfShield::new(),
                oos_output: ControllerOutput::NONE,
                autopilot_guarding: false,
                guard_output: ControllerOutput::NONE,
                guard_hold: None,
                spot_dodge: None,
                spot_output: ControllerOutput::NONE,
            },
            presentation: PresentationState {
                settings_menu: None,
                menu_fighter_kind: None,
                menu_battle_active: false,
                menu_intro_object: None,
            },
        }
    }
    /// Drop every queued tool proposal and its output. Callers add the resets
    /// that differ: menu changes keep reflector/tech edge history, a full
    /// cancellation does not.
    fn clear_tool_proposals(&mut self) {
        self.combat.reflect_output = ControllerOutput::default();
        self.combat.counter.cancel();
        self.combat.counter_output = ControllerOutput::default();
        // Native facts/settings already being read are no longer current, so the
        // old observation must not publish after the new state takes effect.
        self.session_route.observation_sequence =
            self.session_route.observation_sequence.wrapping_add(1);
        self.delivery.mash_stick = None;
        self.delivery.request_seen = None;
        self.survival.oos = Default::default();
        self.survival.oos_output = ControllerOutput::default();
        self.survival.tech_output = TechOutput::default();
        self.combat.posture = None;
        self.combat.posture_target = None;
        self.combat.posture_down = false;
        self.combat.posture_side_aliases = Default::default();
        self.combat.posture_floor_safe = false;
        self.delivery.action_owner = ActionOwnership::new();

        self.survival.guard_hold = None;
        self.survival.spot_dodge = None;
        self.survival.spot_output = ControllerOutput::default();
        self.combat.rule_engine = None;
        self.combat.roll_read_output = ControllerOutput::default();
        self.survival.autopilot_guarding = false;
        self.survival.guard_output = ControllerOutput::default();
        self.combat.ledge = None;
        self.combat.ledge_output = ControllerOutput::default();
        self.combat.ledge_position = None;
        self.combat.ledge_seek_tick = None;
        self.combat.trump_seek_tick = None;
        self.combat.trump = None;
        self.combat.trump_output = ControllerOutput::default();
        self.combat.spacing = None;
        self.combat.spacing_output = Default::default();
        self.combat.fair_followup = None;
        self.combat.fair_output = ControllerOutput::default();
        self.combat.trip_followup = None;
        self.combat.trip_output = ControllerOutput::default();
        self.combat.turbo = None;
        self.combat.dash_pivot = None;
    }
    // Menu choices replace settings; do not let a previous configuration keep
    // an old punish/movement proposal queued. Navigation alone never calls this.
    /// Clears manual-control overlays and their pending ownership/outputs.
    pub(super) fn cancel_manual_tools(&mut self) {
        self.combat.reflector.cancel();
        self.clear_tool_proposals();
        // Clear the current pulse; the next observation reapplies native state.
        if let Some(tech) = self.survival.tech_input.as_mut() {
            tech.cancel_request();
        }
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
            *self = Self::new();
            self.session_route.session = session;
            self.presentation.settings_menu = settings_menu;
            self.presentation.menu_fighter_kind = menu_fighter_kind;
            self.presentation.menu_battle_active = menu_battle_active;
            self.presentation.menu_intro_object = menu_intro_object;
            self.session_route.mapping_index = mapping_index;
        }
        self.session_route.session.ticket()
    }
    // Use for actual cancellation/reassignment. Hitstop does not cancel the
    // session; its next native observation decides whether pulsing continues.
    /// Cancels all pending tool proposals and resets transient assistance state.
    pub(super) fn cancel(&mut self) {
        self.combat.reflector = kirby_assist_core::fighters::game_and_watch::Reflector::new();
        self.combat.counter = kirby_assist_core::fighters::auto_counter::Counter::new();
        self.clear_tool_proposals();

        if let Some(menu) = self.presentation.settings_menu.as_mut() {
            menu.invalidate();
        }
        self.session_route.ledge_roster = None;
        self.session_route.observed_object = None;
        self.session_route.fighter_kind = None;
        self.delivery.evaluated_tick = None;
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
        self.survival.damage_trajectory = None;
        self.survival.damage_geometry = None;
        self.combat.ledge_walk_ready = false;
        self.combat.ledge_walk_motion = None;
        self.combat.ledge_active = false;
        self.delivery.last_output_buttons = 0;
    }
}

// Expired native observations invalidate the old controller association.
