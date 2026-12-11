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
mod stage {
    //! Native stage and movement parameter queries.
    use super::*;

    // Fighter instance parameters are read only while ledge assist is observing.
    // Missing/invalid keys stay None; no character-wide gravity constants are invented.
    /// Reads native vertical air parameters and validates them through `AirPhysics`.
    /// # Safety
    /// `object` must be a live native fighter object.
    pub(in super::super) unsafe fn native_air_physics(
        object: *mut game::Object,
    ) -> Option<kirby_assist_core::shared::observations::gameplay::AirPhysics> {
        kirby_assist_core::shared::observations::gameplay::AirPhysics::new(
            game::param_float(object, super::super::native_params::PARAM_AIR_ACCEL_Y, 0),
            game::param_float(object, super::super::native_params::PARAM_AIR_SPEED_Y_STABLE, 0),
        )
    }

    // Sample support along each possible ground move. Probe a short swept
    // lookahead, including current momentum, to stop walking across a visible edge.
    // This is intentionally conservative on sloped/moving/passable platforms.
    /// Sweeps the fighter's candidate ground movement using native floor probes.
    /// # Safety
    /// `object` must be live and valid for the duration of the native probes.
    pub(in super::super) unsafe fn ground_support(
        object: *mut game::Object,
        position: [f32; 2],
        vx: f32,
    ) -> [bool; 2] {
        // A partially initialized/reset pose must never reach native collision rays.
        if !position
            .iter()
            .chain(std::iter::once(&vx))
            .all(|value| value.is_finite())
        {
            return [false; 2];
        }
        let distance = (vx.abs() * 4.0 + 4.0).clamp(4.0, 16.0);
        [-1.0, 1.0].map(|direction| {
            [1.5, distance].iter().all(|step| {
                let origin = game::Vector2 {
                    x: position[0] + direction * step,
                    y: position[1] + 2.0,
                };
                let delta = game::Vector2 { x: 0.0, y: -6.0 };
                game::ray_check(object, &origin, &delta, true) != 0
            })
        })
    }
}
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

