//! Read-only native observations: physics, floor support, roster and opponents.
//!
//! Resolve an object ID to a fresh game accessor before reading it; never store
//! accessor pointers in policy state. Native calls remain outside STATE locks.
//! Opponent get-up timings come from that opponent's native animation metadata;
//! these are separate from our fighter's attack startup and input recipes.
//! Technical: Implements bounded read-only queries for combat threats, floor
//! support, roster identity, and ledge/opponent observations.
//! Plain English: This module gathers nearby game facts that assistance policies use.
use super::{MANAGER_SLOT, STATE};
use crate::game_reader::{self as game};
/// Maximum number of attack-geometry entries scanned in one frame.
const ATTACK_GEOMETRY_SCAN_BUDGET: usize = (kirby_assist_core::shared::observations::battle_objects::FIGHTER_CAPACITY
    + kirby_assist_core::fighters::game_and_watch::SOURCE_CAPACITY)
    * 8;
use kirby_assist_core::shared::observations::gameplay::frames_until;
use kirby_assist_core::shared::observations::gameplay::MotionTiming;
use kirby_assist_core::shared::observations::gameplay::Opponent;
use kirby_assist_core::fighters::kirby::TripTarget;
use kirby_assist_core::policies::ledge_position::LedgePosition;
use kirby_assist_core::policies::ledge_trap::in_tracking_range;
use kirby_assist_core::policies::ledge_trap::LedgeTrap;
use kirby_assist_core::policies::ledge_trap::CLIFF_CATCH_MOVE;
use kirby_assist_core::policies::ledge_trap::CLIFF_JUMP3;
use kirby_assist_core::config::settings::AssistSettings;
use std::sync::atomic::Ordering;

#[path = "observations/threats.rs"]
mod threats;
#[path = "observations/stage.rs"]
mod stage;
#[path = "observations/opponents.rs"]
mod opponents;
#[path = "observations/identity.rs"]
mod identity;

pub(super) use threats::incoming_fighter_attack;
pub(super) use stage::{ground_support, native_air_physics};
pub(super) use opponents::{posture_opponent, spacing_opponent, combat_targets, rule_targets,
    RuleTargetQuery, tracked_ledge_clock, nearest_ledge_opponent, grab_targets};
pub(crate) use identity::{battle_menu_ready_go, fighter_stock_count, recording_active, recording_result, recording_match_result};
use identity::{active_fighter_manager, fighter_manager_instance, game_entry_id};
#[path = "fighter_roster.rs"]
mod fighter_roster;
pub(crate) use fighter_roster::{fighter_ids, human_fighter, valid_local_route};

/// Tests axis-aligned absolute X/Y deltas against the supplied bounds.
pub(super) fn within_observation_range(
    origin: [f32; 2],
    target: [f32; 2],
    limits: [f32; 2],
) -> bool {
    (target[0] - origin[0]).abs() <= limits[0] && (target[1] - origin[1]).abs() <= limits[1]
}

