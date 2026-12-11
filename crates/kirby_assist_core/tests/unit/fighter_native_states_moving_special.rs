use super::*;

#[test]
fn final_smash_ranges_keep_gaps_boundaries_and_kind_ownership() {
    use crate::fighters::fighter_kinds as kind;
    use fighter_status as fs;
    for (fighter, first, last) in [
        (
            kind::MR_GAME_AND_WATCH,
            fs::GAMEWATCH_FINAL_WAIT,
            fs::GAMEWATCH_FINAL_END,
        ),
        (kind::CLOUD, fs::CLOUD_FINAL_DASH, fs::CLOUD_FINAL2_END),
        (kind::MYTHRA, fs::ELIGHT_FINAL_READY, fs::ELIGHT_FINAL_END),
        (
            kind::MYTHRA,
            fs::ELIGHT_FINAL_SCENE03,
            fs::ELIGHT_FINAL_SCENE04,
        ),
        (
            kind::ROBIN,
            fs::REFLET_FINAL_START,
            fs::REFLET_FINAL_CHROM_EXIT,
        ),
        (kind::ROBIN, fs::REFLET_FINAL_HIT, fs::REFLET_FINAL_ATTACK),
    ] {
        for status in first..=last {
            assert!(fighter_noncombat(fighter, status));
            assert!(!fighter_noncombat(kind::MARIO, status));
        }
        assert!(!fighter_noncombat(fighter, first - 1));
        assert!(!fighter_noncombat(fighter, last + 1));
    }
    for status in fs::ELIGHT_FINAL_END + 1..fs::ELIGHT_FINAL_SCENE03 {
        assert!(!fighter_noncombat(kind::MYTHRA, status));
    }
    for status in fs::REFLET_FINAL_CHROM_EXIT + 1..fs::REFLET_FINAL_HIT {
        assert!(!fighter_noncombat(kind::ROBIN, status));
    }
}

#[test]
fn permits_ground_movement_but_not_guard_landing_or_airborne_lockout() {
    for status in [
        status::WAIT,
        status::WALK,
        status::DASH,
        status::RUN,
        status::TURN_RUN_BRAKE,
        status::JUMP_SQUAT,
        status::SQUAT_WAIT,
    ] {
        assert!(moving_down_special_input(status, situation::GROUND));
    }
    for status in [status::LANDING, status::GUARD, status::SPECIAL_LW] {
        assert!(!moving_down_special_input(status, situation::GROUND));
    }
    assert!(!moving_down_special_input(status::FALL, situation::AIR));
}
