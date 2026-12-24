//! Native manager identity and controller routes.
use super::MANAGER_SLOT;
use crate::game_reader as game;
use std::sync::atomic::Ordering;
mod identity;
mod roster;
use identity::{active_fighter_manager, fighter_manager_instance, game_entry_id};
#[cfg(not(test))]
pub(crate) use identity::final_state;
pub(crate) use identity::{
    battle_menu_ready_go, fighter_resources, recording_active,
    battle_phase, BattlePhase, recording_match_result, recording_total_fighter_count,
};
pub(crate) use roster::{local_accessor, read_roster, valid_local_route};
