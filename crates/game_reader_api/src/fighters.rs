//! Native fighter identifiers and observation vocabulary.
/// Native IDs, including non-playable forms and the random selection sentinel.
pub mod fighter_kinds {
    include!(concat!(env!("OUT_DIR"), "/fighter_kinds.rs"));
    pub const PLAYABLE_KIND_COUNT: i32 = SORA + 1;
}

pub mod native_states {
    pub mod fighter_status {
        //! Fighter-specific status IDs verified against the pinned native constant table.
        //! The fighter prefix matters because the same number can mean different states.

        include!(concat!(env!("OUT_DIR"), "/fighter_status.rs"));
    }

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

    /// Native transition-term IDs from the pinned `skyline-smash` constant table.
    pub mod transition_terms {
        include!(concat!(env!("OUT_DIR"), "/transition_terms.rs"));
    }

    /// Native work IDs used by the read-only Switch adapter.
    pub mod work_ids {
        include!(concat!(env!("OUT_DIR"), "/work_ids.rs"));
    }

    /// The last damage update can report an expired countdown down to -1.
    /// Preserve that observation for recovery and reject invalid work values.
    pub fn valid_damage_reaction(frames: f32) -> bool {
        frames.is_finite() && frames >= -1.
    }

    pub fn up_special_status(kind: i32, status: i32) -> bool {
        use self::fighter_status as fs;
        use super::fighter_kinds as kind;
        status == status::SPECIAL_HI || include!(concat!(env!("OUT_DIR"), "/recovery_status.rs"))
    }
}
