//! Technical: Collects live fighter observations and coordinates read-only
//! native facts with portable policy state.
//! Plain English: This module watches the active fighter and passes copied
//! information to the assistance logic.
use super::*;

#[path = "observation/admission.rs"]
mod admission;
#[path = "observation/collection.rs"]
mod collection;
#[path = "observation/combat_collection.rs"]
mod combat_collection;
#[path = "observation/damage_collection.rs"]
mod damage_collection;
#[path = "observation/defense_collection.rs"]
mod defense_collection;
#[path = "../../live/decisions/defense_sampling.rs"]
mod defense_sampling;
#[path = "observation/ledge_collection.rs"]
mod ledge_collection;
#[path = "../../live/decisions/ledge_sampling.rs"]
mod ledge_sampling;
#[path = "observation/native_basics.rs"]
mod native_basics;
#[path = "../../live/decisions/publication.rs"]
mod publication;
#[path = "../../live/decisions/reaction_sampling.rs"]
mod reaction_sampling;
#[path = "observation/snapshot.rs"]
mod snapshot;
#[path = "../../live/decisions/survival_sampling.rs"]
mod survival_sampling;

use self::admission::*;
use self::collection::*;
use self::combat_collection::*;
use self::damage_collection::*;
use self::defense_collection::*;
use self::defense_sampling::*;
use self::ledge_collection::*;
use self::ledge_sampling::*;
use self::native_basics::*;
use self::publication::*;
use self::reaction_sampling::*;
use self::snapshot::*;
use self::survival_sampling::*;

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
    let policy = snapshot_observation_policy(fighter_kind, own.native.status, &config);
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
        own.native.status,
        discover_roster,
    ) else {
        return;
    };
    if !config.controls.enabled || !game::is_active(object_id) || out_of_play(own.native.status) {
        if let Ok(mut state) = STATE.lock() {
            if publication.accepts_at(&state, observation_sequence) {
                state.cancel();
            }
        }
        return;
    }
    let tech_obs = observe_tech_state(
        &reads,
        object,
        own.native.stopped,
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
    if !game::complete() {
        if let Ok(mut state) = STATE.lock() { state.cancel(); }
        return;
    }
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
