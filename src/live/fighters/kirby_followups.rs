//! Kirby-specific follow-up admission and state lifecycle.
//! Technical: Adapts native fighter observations into core Kirby trip and forward-air
//! follow-up state machines, then returns controller outputs.
//! Plain English: This module handles Kirby-only follow-up behavior using observed
//! game state and generated controller input.
use kirby_assist_core::shared::observations::gameplay::ControllerOutput;
use kirby_assist_core::fighters::kirby::FairContext;
use kirby_assist_core::fighters::kirby::FairFollowup;
use kirby_assist_core::fighters::kirby::TripContext;
use kirby_assist_core::fighters::kirby::TripFollowup;
use kirby_assist_core::fighters::kirby::TripTargets;
use kirby_assist_core::fighters::native_states::status;
use kirby_assist_core::shared::timing::motion_hash;
use kirby_assist_core::shared::timing::MOTION_ATTACK_AIR_F;

/// Kirby-owned state and proposals, reset with the local fighter association.
pub(super) struct Runtime {
    pub(super) fair_followup: Option<FairFollowup>,
    pub(super) fair_output: ControllerOutput,
    pub(super) trip_followup: Option<TripFollowup>,
    pub(super) trip_output: ControllerOutput,
}

impl Runtime {
    pub(super) const fn new() -> Self {
        Self {
            fair_followup: None,
            fair_output: ControllerOutput::NONE,
            trip_followup: None,
            trip_output: ControllerOutput::NONE,
        }
    }

    pub(super) fn sample(
        &mut self,
        kind: i32,
        combo_enabled: bool,
        fair_enabled: bool,
        trip_enabled: bool,
        allowed: [bool; 2],
        fair_context: FairContext,
        velocity_y: f32,
        trip_context: TripContext,
    ) {
        if !is_kirby(kind) {
            *self = Self::new();
            return;
        }
        self.fair_output = fair(
            &mut self.fair_followup, combo_enabled && fair_enabled,
            allowed[0], fair_context, velocity_y,
        );
        self.trip_output = trip(
            &mut self.trip_followup, combo_enabled && trip_enabled,
            allowed[1], trip_context,
        );
    }

    pub(super) fn cancel_trip(&mut self) {
        if let Some(tool) = self.trip_followup.as_mut() {
            tool.cancel_pending();
        }
        self.trip_output = ControllerOutput::NONE;
    }

    pub(super) fn cancel_fair(&mut self) {
        if let Some(tool) = self.fair_followup.as_mut() {
            tool.cancel_pending();
        }
        self.fair_output = ControllerOutput::NONE;
    }

    pub(super) fn cancel_non_owner(
        &mut self,
        keep: Option<kirby_assist_core::shared::controller::action_owner::Owner>,
    ) {
        use kirby_assist_core::shared::controller::action_owner::Owner;
        if keep != Some(Owner::Trip) && self.trip_output.owned != 0 {
            self.cancel_trip();
        }
        if keep != Some(Owner::Fair) && self.fair_output.owned != 0 {
            self.cancel_fair();
        }
    }
}

/// Compares a native fighter-kind value with Kirby's catalog ID.
pub(super) fn is_kirby(kind: i32) -> bool {
    kirby_assist_core::fighters::kirby::supports_fair_followup(kind)
}

/// Enables trip assistance only when it is not suspended, configured,
/// and the fighter kind is Kirby.
pub(super) fn trip_enabled(suspended: bool, enabled: bool, kind: i32) -> bool {
    !suspended && enabled && kirby_assist_core::fighters::kirby::supports_trip_followup(kind)
}

/// Admits trip watching for enabled side/down tilts or a queued follow-up.
///
/// Watching means gathering target facts; it does not yet authorize an attack.
/// The core state machine checks those facts and returns a controller proposal.
/// Callers must still apply mode, session, and competing-owner admission.
pub(super) fn trip_watch(enabled: bool, status: i32, queued: bool) -> bool {
    enabled && (matches!(status, status::ATTACK_S3 | status::ATTACK_LW3) || queued)
}

/// Reads the core trip-follow-up watch state when one exists.
pub(super) fn watching(state: &Option<TripFollowup>) -> bool {
    state.as_ref().is_some_and(TripFollowup::watching)
}

/// Reads the core forward-air follow-up active state when one exists.
pub(super) fn fair_active(state: &Option<FairFollowup>) -> bool {
    state.as_ref().is_some_and(FairFollowup::active)
}

/// Stores the copied native fighter fields consumed by follow-up policies.
pub(super) struct Observation {
    /// Native battle-object ID for the observed fighter.
    pub object: u32,
    /// Native fighter-kind value used for fighter-specific policy gates.
    pub kind: i32,
    /// Native status identifier at observation time.
    pub status: i32,
    /// Native ground/air situation identifier.
    pub situation: i32,
    /// Hash of the current native motion.
    pub motion: u64,
    /// Current frame position within the native motion.
    pub frame: f32,
    /// Native motion playback-rate value.
    pub rate: f32,
    /// Whether native game stop is active for this fighter.
    pub stopped: bool,
    /// Native facing direction used by directional follow-up logic.
    pub facing: f32,
}

/// Builds a trip-policy context from the observation and target snapshot.
pub(super) fn trip_context(
    observation: &Observation,
    enabled: bool,
    targets: TripTargets,
) -> TripContext {
    TripContext {
        object: observation.object,
        kirby: enabled && kirby_assist_core::fighters::kirby::supports_trip_followup(observation.kind),
        status: observation.status,
        motion: observation.motion,
        frame: observation.frame,
        grounded: observation.situation == kirby_assist_core::fighters::native_states::situation::GROUND,
        stopped: observation.stopped,
        facing: observation.facing,
        targets,
    }
}

/// Builds a forward-air policy context and evaluates hit state only inside
/// the supplied hit window.
pub(super) fn fair_context(
    observation: &Observation,
    hit_window: bool,
    hit: impl FnOnce() -> bool,
) -> FairContext {
    FairContext {
        object: observation.object,
        kirby: is_kirby(observation.kind),
        status: observation.status,
        motion: observation.motion,
        frame: observation.frame,
        rate: observation.rate,
        grounded: observation.situation == kirby_assist_core::fighters::native_states::situation::GROUND,
        stopped: observation.stopped,
        facing: observation.facing,
        hit_now: is_kirby(observation.kind) && hit_window && hit(),
    }
}

/// Admits forward-air hit observation only for enabled Kirby forward-air
/// or its landing status when assistance is not suspended.
pub(super) fn fair_hit_window(
    suspended: bool,
    is_kirby: bool,
    enabled: bool,
    status: i32,
    motion: u64,
) -> bool {
    !suspended
        && is_kirby
        && enabled
        && (status == status::ATTACK_AIR && motion == MOTION_ATTACK_AIR_F
            || status == status::LANDING_ATTACK_AIR && motion == motion_hash("landing_air_f"))
}

/// Samples or clears the fair-follow-up state machine and returns its
/// controller output.
pub(super) fn fair(
    state: &mut Option<FairFollowup>,
    enabled: bool,
    allowed: bool,
    context: FairContext,
    velocity_y: f32,
) -> ControllerOutput {
    if enabled && context.kirby {
        state
            .get_or_insert_with(FairFollowup::default)
            .sample_with_velocity(allowed, context, velocity_y)
    } else {
        *state = None;
        ControllerOutput::default()
    }
}

/// Samples or clears the trip-follow-up state machine and returns its
/// controller output.
pub(super) fn trip(
    state: &mut Option<TripFollowup>,
    enabled: bool,
    allowed: bool,
    context: TripContext,
) -> ControllerOutput {
    if enabled && context.kirby {
        state
            .get_or_insert_with(TripFollowup::default)
            .sample(allowed, context)
    } else {
        *state = None;
        ControllerOutput::default()
    }
}
