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
const ATTACK_GEOMETRY_SCAN_BUDGET: usize = 32;
use kirby_assist_core::shared::observations::gameplay::frames_until;
use kirby_assist_core::shared::observations::gameplay::MotionTiming;
use kirby_assist_core::shared::observations::gameplay::Opponent;
use kirby_assist_core::fighters::kirby::{TripTarget, TripTargets};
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
        [-1., 1.].map(|direction| supported_path(object, position, direction, distance))
    }

    /// Check intervening floor too. A second platform may support just the endpoint.
    pub(in super::super) unsafe fn supported_path(
        object: *mut game::Object,
        position: [f32; 2],
        direction: f32,
        distance: f32,
    ) -> bool {
        if !position.iter().all(|v| v.is_finite()) || direction.abs() != 1.
            || !(4. ..=16.).contains(&distance)
        {
            return false;
        }
        let intervals = ((distance - 1.5) / 2.).ceil() as u32;
        (0..=intervals).all(|i| {
            let step = 1.5 + (distance - 1.5) * (i as f32 / intervals as f32);
            let origin = game::Vector2 {
                x: position[0] + direction * step,
                y: position[1] + 2.0,
            };
            let delta = game::Vector2 { x: 0.0, y: -6.0 };
            game::ray_check(object, &origin, &delta, true) != 0
        })
    }
}
#[path = "observations/opponents.rs"]
mod opponents;
#[path = "observations/identity.rs"]
mod identity;

#[cfg(test)]
pub(super) use opponents::spacing_opponent;
#[cfg(test)]
pub(super) use threats::incoming_fighter_attack;
#[cfg(test)]
pub(super) use stage::supported_path;
pub(super) use threats::incoming_fighter_assessment;
pub(super) use stage::ground_support;
pub(super) use opponents::{posture_opponent, spacing_opponent_ranked, combat_targets, rule_targets,
    RuleTargetQuery, tracked_ledge_clock, nearest_ledge_opponent, grab_targets};
pub(crate) use identity::{battle_menu_ready_go, fighter_hit_points, fighter_is_cpu, fighter_stock_count, recording_active, recording_entry_count, recording_result, recording_match_result};
use identity::{active_fighter_manager, fighter_manager_instance, game_entry_id};
#[path = "fighter_roster.rs"]
mod fighter_roster;
pub(crate) use fighter_roster::{fighter_ids, human_fighter, roster_with_missing_entries, valid_local_route};

/// Tests axis-aligned absolute X/Y deltas against the supplied bounds.
pub(super) fn within_observation_range(
    origin: [f32; 2],
    target: [f32; 2],
    limits: [f32; 2],
) -> bool {
    (target[0] - origin[0]).abs() <= limits[0] && (target[1] - origin[1]).abs() <= limits[1]
}

