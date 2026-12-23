//! Shared read-only native state vocabulary (skyline-smash d2ca90d lua_const).
//! Own incapacitation and opponent punishability are deliberately distinct.
pub mod fighter_status {
    //! Fighter-specific status IDs verified against the pinned native constant table.
    //! The fighter prefix matters because the same number can mean different states.

    include!(concat!(env!("OUT_DIR"), "/fighter_status.rs"));
}

// The native status number alone is ambiguous. Always check the owning fighter.
mod kind_statuses {
    use super::fighter_status as fs;
    use crate::fighters::fighter_kinds as kind;
    include!(concat!(env!("OUT_DIR"), "/kind_statuses.rs"));

    pub fn up_special_status(fighter: i32, status: i32) -> bool {
        status == super::status::SPECIAL_HI || recovery_status(fighter, status)
    }
}
pub use kind_statuses::up_special_status;

pub mod status {
    include!(concat!(env!("OUT_DIR"), "/shared_status.rs"));
}

/// Ground-touch masks from the pinned `skyline-smash` lua_const table.
pub mod ground_touch {
    include!(concat!(env!("OUT_DIR"), "/ground_touch.rs"));
}

/// `SITUATION_KIND_*` values from the pinned `skyline-smash` lua_const table.
pub mod situation {
    /// Fighter is standing on the stage or another solid surface.
    pub const GROUND: i32 = 0;
    /// Fighter is attached to a ledge.
    pub const CLIFF: i32 = 1;
    /// Fighter is airborne.
    pub const AIR: i32 = 2;
    pub const WATER: i32 = 3;
    pub const RESTRAINT: i32 = 4;
    pub const OUTFIELD: i32 = 5;
    pub const LADDER: i32 = 6;
    pub const ODD: i32 = 7;
    /// Adapter could not read a valid native situation for the fighter.
    pub const UNAVAILABLE: i32 = -1;

    // AttackData.situation is a bitmask, not a SITUATION_KIND value.
    /// Attack hitbox can connect with grounded targets.
    pub const ATTACK_GROUND_MASK: u16 = 1;
    /// Attack hitbox can connect with airborne targets.
    pub const ATTACK_AIR_MASK: u16 = 2;
}

/// Ordinary grounded movement can start down-special from controller input
/// even when the transition term is not yet enabled for the current status.
/// Native input handling still decides whether the move actually starts.
pub fn moving_down_special_input(status: i32, situation: i32) -> bool {
    situation == situation::GROUND
        && matches!(status,
            status::WAIT | status::WALK..=status::JUMP_SQUAT
            | status::SQUAT..=status::SQUAT_RV)
}

#[cfg(test)]
#[path = "../../tests/unit/fighter_native_states_moving_special.rs"]
mod moving_special_tests;

/// Native transition-term IDs from the pinned `skyline-smash` constant table.
pub mod transition_terms {
    include!(concat!(env!("OUT_DIR"), "/transition_terms.rs"));
}

/// Native work IDs used by the read-only Switch adapter.
pub mod work_ids {
    include!(concat!(env!("OUT_DIR"), "/work_ids.rs"));
}

pub use status::{
    CAPTURE_PULLED, CATCH, CATCH_DASH, CATCH_DASH_PULL, CATCH_PULL, CATCH_TURN, ESCAPE, ESCAPE_AIR,
    ESCAPE_AIR_SLIDE, ESCAPE_B, ESCAPE_F, GUARD, GUARD_DAMAGE, GUARD_OFF, GUARD_ON, THROW, THROWN,
};

/// Whether the fighter is in an ordinary jump or fall, excluding recovery,
/// tumble, attacks, and air dodges.
pub fn jump_or_fall(status: i32) -> bool {
    matches!(status, status::JUMP | status::JUMP_AERIAL | status::FALL | status::FALL_AERIAL)
}

/// Special captures/final victims are not ordinary combat targets, even when a
/// transient LinkModule capture link is absent or uses a move-specific link.
pub fn captured_or_scripted(status: i32) -> bool {
    matches!(status,
        status::CAPTURE_PULLED..=status::THROWN
        | status::CLUNG_GANON..=status::SHOULDERED_DONKEY_THROWN
        | status::SWALLOWED..=status::CAPTURE_DAMAGE_YOSHI
        | status::CATCHED_REFLET..=status::CAPTURE_MASTERHAND
        | status::GIMMICK_EATEN
        | status::DEMO..=status::KASEY_WARP
        | status::CLIFF_ROBBED..=status::METAKNIGHT_FINAL_DAMAGE_FALL
        | status::FINAL_VISUAL_ATTACK_OTHER..=status::PSYCHOBREAK
        | status::RYU_FINAL_DAMAGE..=status::RYU_FINAL_DAMAGE_FLY
        | status::CLOUD_FINAL_DAMAGE_FLY..=status::RIDLEY_FINAL_TARGET_END
        | status::CATCHED_RIDLEY..=status::STABBED_DAMAGE
        | status::SWING_GAOGAEN_CATCHED..=status::CAPTURE_WAIT_OCTOPUS
        | status::SIMON_FINAL_TARGET_START..=status::BRAVE_FINAL_TARGET_END
        | status::BUDDY_FINAL_TARGET_START..=status::TANTAN_FINAL_TARGET_END
        | status::CATCHED_PICKEL_TROLLEY..=status::EDGE_FINAL_TARGET_END
        | status::CAPTURE_TRAIL_KEYHOLE..=status::STANDBY
        | status::ENTRY..=status::LOSE
        | status::FINAL)
}

pub const DAMAGE_INPUT_BUFFER_FRAMES: f32 = 9.;

/// The last damage update can report an expired countdown down to -1.
/// Preserve that observation for recovery and reject invalid work values.
pub fn valid_damage_reaction(frames: f32) -> bool {
    frames.is_finite() && frames >= -1.
}

pub fn airborne_damage(status: i32, situation: i32) -> bool {
    situation == self::situation::AIR && (status::DAMAGE_AIR..=status::DAMAGE_FALL).contains(&status)
}

/// Ordinary airborne damage permits fresh recovery inputs only near its native
/// countdown end. This does not resume interrupted input tapes or forced states.
pub fn airborne_damage_input(status: i32, situation: i32, remaining: Option<f32>) -> bool {
    airborne_damage(status, situation)
        && remaining.is_some_and(|frames| {
            valid_damage_reaction(frames) && frames <= DAMAGE_INPUT_BUFFER_FRAMES
        })
}

/// Abort existing input tapes on unreadable or forced states, without disabling native
/// mash/tech safety. Do not resume an old attack after a stun/capture ends.
pub fn sequence_interrupted(status: i32) -> bool {
    status < status::WAIT
        || captured_or_scripted(status)
        || matches!(status,
        status::REBOUND_STOP..=status::REBOUND_JUMP
        | status::DAMAGE..=status::DOWN_WAIT_CONTINUE
        | status::DOWN_DAMAGE..=status::BIND
        | status::SLIP..=status::SLIP_WAIT
        | status::SWIM_DIVE..=status::REBIRTH
        | status::TREAD_DAMAGE..=status::TREAD_FALL
        | status::BURY..=status::HAMMER_LANDING
        | status::KILLER
        | status::GENESIS_SHOOT_START..=status::GENESIS_GET
        | status::LADDER_CATCH..=status::LADDER_END
        | status::SAVING_DAMAGE..=status::SAVING_DAMAGE_FLY
        | status::SAVING_DAMAGE_AIR
        | status::METAMON_OUT..=status::BOSS_DEAD
        | status::DAMAGE_SLEEP_START..=status::SLEEP_END
        | status::GIMMICK_JUMP_BOARD..=status::DAMAGE_FLY_REFLECT_JUMP_BOARD
        | status::TRAIL_REBOUND)
}

/// These vulnerable bodies may be hit by a configured shield backup, but an
/// ordinary grab must not be chosen for their downed/buried/frozen states.
pub fn ordinary_grab_immune(status: i32) -> bool {
    matches!(
        status,
        status::DOWN..=status::LAY_DOWN
            | status::DOWN_DAMAGE..=status::DOWN_REFLECT_LR
            | status::SHIELD_BREAK_DOWN
            | status::SLIP..=status::SLIP_WAIT
            | status::BURY..=status::ICE_JUMP
    )
}

/// Private status values overlap across fighters. Apply these forced-state
/// meanings only to the native kind that owns them.
pub fn fighter_sequence_interrupted(kind: i32, status: i32) -> bool {
    sequence_interrupted(status)
        || fighter_noncombat(kind, status)
        || kind_statuses::forced_status(kind, status)
}

/// Inactive swap forms and known Final Smash actors are not ordinary punish
/// targets, even through a transient missing capture link.
pub fn fighter_noncombat(kind: i32, status: i32) -> bool {
    kind_statuses::noncombat_status(kind, status)
}
