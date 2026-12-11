//! Verified kind-specific native status tables from skyline-smash d2ca90d:
//! Final Smash phases, SPECIAL_HI continuations, inactive swap-form standby and
//! forced-state statuses. Private status numbers overlap across fighters, and a
//! large custom number or previous Up-B alone proves nothing: look a status up
//! only for the native kind that owns it.
use super::fighter_status as fs;
use crate::fighters::fighter_kinds as kind;

/// Inactive swap forms and Final Smash phases; do not apply these numbers to
/// another fighter where they may mean ordinary attacks or recovery.
pub(super) fn noncombat_status(fighter: i32, status: i32) -> bool {
    final_status(fighter, status) || standby_statuses(fighter).contains(&status)
}

/// Kind-specific stun/exit states that end an input sequence.
pub(super) fn forced_status(fighter: i32, status: i32) -> bool {
    forced_statuses(fighter).contains(&status)
}

/// Ordinary SPECIAL_HI plus the verified kind-specific continuations.
pub fn up_special_status(fighter: i32, status: i32) -> bool {
    status == super::status::SPECIAL_HI || up_special_statuses(fighter).contains(&status)
}

/// Inactive swap-form statuses for Pokémon Trainer and Pyra/Mythra.
fn standby_statuses(fighter: i32) -> &'static [i32] {
    match fighter {
        kind::SQUIRTLE => &[fs::PZENIGAME_SPECIAL_LW_STANDBY],
        kind::IVYSAUR => &[fs::PFUSHIGISOU_SPECIAL_LW_STANDBY],
        kind::CHARIZARD => &[fs::PLIZARDON_SPECIAL_LW_STANDBY],
        kind::PYRA => &[fs::EFLAME_SPECIAL_LW_STANDBY],
        kind::MYTHRA => &[fs::ELIGHT_SPECIAL_LW_STANDBY],
        _ => &[],
    }
}

/// Fighter-specific damage and swap-exit states that interrupt assistance.
fn forced_statuses(fighter: i32) -> &'static [i32] {
    match fighter {
        kind::DIDDY_KONG => &[
            fs::DIDDY_SPECIAL_S_DAMAGE_FALL,
            fs::DIDDY_SPECIAL_HI_CHARGE_DAMAGE,
            fs::DIDDY_SPECIAL_HI_UPPER_DAMAGE,
        ],
        kind::GRENINJA => &[fs::GEKKOUGA_SPECIAL_HI_WALL_DAMAGE],
        kind::BOWSER_JR => &[fs::KOOPAJR_SPECIAL_HI_DAMAGE_END],
        kind::SQUIRTLE => &[fs::PZENIGAME_SPECIAL_LW_OUT],
        kind::IVYSAUR => &[fs::PFUSHIGISOU_SPECIAL_LW_OUT],
        kind::CHARIZARD => &[fs::PLIZARDON_SPECIAL_LW_OUT],
        kind::PYRA => &[fs::EFLAME_SPECIAL_LW_OUT],
        kind::MYTHRA => &[fs::ELIGHT_SPECIAL_LW_OUT],
        _ => &[],
    }
}

/// Verified Final Smash phases for the requested fighter kind.
fn final_status(fighter: i32, status: i32) -> bool {
    match fighter {
        kind::DONKEY_KONG => matches!(status, fs::DONKEY_FINAL_ATTACK..=fs::DONKEY_FINAL_END),
        kind::LINK => matches!(status, fs::LINK_FINAL_DASH..=fs::LINK_FINAL_COMBO),
        kind::SAMUS => matches!(status, fs::SAMUS_FINAL_SZEROSUIT..=fs::SAMUS_FINAL_END_A),
        kind::YOSHI => matches!(status, fs::YOSHI_FINAL_DASH..=fs::YOSHI_FINAL_END),
        kind::KIRBY => matches!(status, fs::KIRBY_FINAL_CALLING..=fs::KIRBY_FINAL_END),
        kind::FOX => matches!(status, fs::FOX_FINAL_READY..=fs::FOX_FINAL_END),
        kind::PIKACHU => matches!(status, fs::PIKACHU_FINAL_DASH..=fs::PIKACHU_FINAL_END),
        kind::LUIGI => matches!(status, fs::LUIGI_FINAL_VACUUM..=fs::LUIGI_FINAL_FAIL),
        kind::NESS => matches!(status, fs::NESS_FINAL_ATTACK),
        kind::CAPTAIN_FALCON => matches!(status, fs::CAPTAIN_FINAL_RIDE..=fs::CAPTAIN_FINAL_END),
        kind::JIGGLYPUFF => matches!(status, fs::PURIN_FINAL_WAIT..=fs::PURIN_FINAL_END),
        kind::BOWSER => matches!(status, fs::KOOPA_FINAL_END),
        kind::SHEIK => matches!(status, fs::SHEIK_FINAL_START..=fs::SHEIK_FINAL_END),
        kind::ZELDA => matches!(status, fs::ZELDA_FINAL_START..=fs::ZELDA_FINAL_END),
        kind::FALCO => matches!(status, fs::FALCO_FINAL_READY..=fs::FALCO_FINAL_END),
        kind::MARTH => matches!(status, fs::MARTH_FINAL_DASH..=fs::MARTH_FINAL_END),
        kind::GANONDORF => matches!(status, fs::GANON_FINAL_ATTACK..=fs::GANON_FINAL_END),
        kind::MEWTWO => matches!(status, fs::MEWTWO_FINAL_END),
        kind::ROY | kind::CHROM => matches!(status, fs::ROY_FINAL_END..=fs::ROY_FINAL_ATTACK),
        kind::MR_GAME_AND_WATCH => {
            matches!(status, fs::GAMEWATCH_FINAL_WAIT..=fs::GAMEWATCH_FINAL_END)
        }
        kind::META_KNIGHT => matches!(
            status,
            fs::METAKNIGHT_FINAL_HIT_WAIT..=fs::METAKNIGHT_FINAL_END
        ),
        kind::PIT | kind::DARK_PIT => matches!(status, fs::PIT_FINAL_WAIT..=fs::PIT_FINAL_END),
        kind::ZERO_SUIT_SAMUS => matches!(
            status,
            fs::SZEROSUIT_FINAL_LOCK_ON..=fs::SZEROSUIT_FINAL_END
        ),
        kind::WARIO => matches!(status, fs::WARIO_FINAL_DASH..=fs::WARIO_FINAL_END),
        kind::SNAKE => matches!(status, fs::SNAKE_FINAL_LOCK_ON..=fs::SNAKE_FINAL_APPEAL),
        kind::IKE => matches!(status, fs::IKE_FINAL_HIT..=fs::IKE_FINAL_END),
        kind::DIDDY_KONG => matches!(status, fs::DIDDY_FINAL_START..=fs::DIDDY_FINAL_END),
        kind::LUCAS => matches!(status, fs::LUCAS_FINAL_ATTACK),
        kind::SONIC => matches!(status, fs::SONIC_FINAL_END),
        kind::KING_DEDEDE => matches!(status, fs::DEDEDE_FINAL_READY..=fs::DEDEDE_FINAL_END),
        kind::OLIMAR => matches!(status, fs::PIKMIN_FINAL_FLY..=fs::PIKMIN_FINAL_END),
        kind::LUCARIO => matches!(status, fs::LUCARIO_FINAL_ENTRY..=fs::LUCARIO_FINAL_END),
        kind::ROB => matches!(status, fs::ROBOT_FINAL_LOOP..=fs::ROBOT_FINAL_END),
        kind::WOLF => matches!(status, fs::WOLF_FINAL_JUMP..=fs::WOLF_FINAL_END),
        kind::VILLAGER => matches!(status, fs::MURABITO_FINAL_SURPRISE..=fs::MURABITO_FINAL_END),
        kind::MEGA_MAN => matches!(status, fs::ROCKMAN_FINAL_INHALE..=fs::ROCKMAN_FINAL_END),
        kind::WII_FIT_TRAINER => matches!(status, fs::WIIFIT_FINAL_HOLD..=fs::WIIFIT_FINAL_END),
        kind::LITTLE_MAC => matches!(status, fs::LITTLEMAC_FINAL_DASH..=fs::LITTLEMAC_FINAL_END),
        kind::GRENINJA => matches!(status, fs::GEKKOUGA_FINAL_WAIT..=fs::GEKKOUGA_FINAL_END),
        kind::PALUTENA => matches!(
            status,
            fs::PALUTENA_FINAL_WAIT..=fs::PALUTENA_FINAL_BEAM_END
        ),
        kind::PAC_MAN => matches!(status, fs::PACMAN_FINAL_MOVE..=fs::PACMAN_FINAL_END),
        kind::ROBIN => {
            matches!(status, fs::REFLET_FINAL_START..=fs::REFLET_FINAL_CHROM_EXIT | fs::REFLET_FINAL_HIT..=fs::REFLET_FINAL_ATTACK)
        }
        kind::SHULK => matches!(status, fs::SHULK_FINAL_READY..=fs::SHULK_FINAL_END),
        kind::BOWSER_JR => matches!(status, fs::KOOPAJR_FINAL_DRAW..=fs::KOOPAJR_FINAL_END),
        kind::DUCK_HUNT => matches!(status, fs::DUCKHUNT_FINAL_READY..=fs::DUCKHUNT_FINAL_END),
        kind::RYU | kind::KEN => matches!(status, fs::RYU_FINAL_JUMP..=fs::RYU_FINAL2_AIR_END),
        kind::CLOUD => matches!(status, fs::CLOUD_FINAL_DASH..=fs::CLOUD_FINAL2_END),
        kind::CORRIN => matches!(status, fs::KAMUI_FINAL_READY..=fs::KAMUI_FINAL_END),
        kind::BAYONETTA => matches!(
            status,
            fs::BAYONETTA_FINAL_START..=fs::BAYONETTA_FINAL_END_AFTER
        ),
        kind::RIDLEY => matches!(status, fs::RIDLEY_FINAL_DASH..=fs::RIDLEY_FINAL_END),
        kind::SIMON => matches!(status, fs::SIMON_FINAL_READY..=fs::SIMON_FINAL_END),
        kind::KING_K_ROOL => matches!(status, fs::KROOL_FINAL_DASH..=fs::KROOL_FINAL_END),
        kind::INCINEROAR => matches!(status, fs::GAOGAEN_FINAL_DASH..=fs::GAOGAEN_FINAL_END),
        kind::MII_BRAWLER => matches!(status, fs::MIIFIGHTER_FINAL_HIT..=fs::MIIFIGHTER_FINAL_END),
        kind::MII_SWORDFIGHTER => matches!(
            status,
            fs::MIISWORDSMAN_FINAL_HOLD..=fs::MIISWORDSMAN_FINAL_END
        ),
        kind::MII_GUNNER => matches!(status, fs::MIIGUNNER_FINAL_LOOP..=fs::MIIGUNNER_FINAL_END),
        kind::ICE_CLIMBERS_POPO | kind::ICE_CLIMBERS_NANA => {
            matches!(status, fs::POPO_FINAL_PARTNER..=fs::POPO_FINAL_HANG)
        }
        kind::MII_ENEMY_S => matches!(status, fs::MIIENEMYS_FINAL_HOLD..=fs::MIIENEMYS_FINAL_END),
        kind::JOKER => matches!(status, fs::JACK_FINAL_TURN_DASH..=fs::JACK_FINAL_END),
        kind::HERO => matches!(status, fs::BRAVE_FINAL_READY..=fs::BRAVE_FINAL_END),
        kind::BANJO_AND_KAZOOIE => matches!(status, fs::BUDDY_FINAL_READY..=fs::BUDDY_FINAL_END),
        kind::TERRY => matches!(status, fs::DOLLY_FINAL_READY..=fs::DOLLY_FINAL_END),
        kind::BYLETH => matches!(status, fs::MASTER_FINAL_READY..=fs::MASTER_FINAL_END),
        kind::MIN_MIN => matches!(status, fs::TANTAN_FINAL_READY..=fs::TANTAN_FINAL_END),
        kind::STEVE => matches!(status, fs::PICKEL_FINAL_READY..=fs::PICKEL_FINAL_END),
        kind::SEPHIROTH => matches!(status, fs::EDGE_FINAL_READY..=fs::EDGE_FINAL_END),
        kind::PYRA => matches!(status, fs::EFLAME_FINAL_READY..=fs::EFLAME_FINAL_END),
        kind::MYTHRA => {
            matches!(status, fs::ELIGHT_FINAL_READY..=fs::ELIGHT_FINAL_END | fs::ELIGHT_FINAL_SCENE03..=fs::ELIGHT_FINAL_SCENE04)
        }
        kind::KAZUYA => matches!(status, fs::DEMON_FINAL_READY..=fs::DEMON_FINAL_END),
        kind::SORA => matches!(status, fs::TRAIL_FINAL_READY..=fs::TRAIL_FINAL_END),
        _ => false,
    }
}

/// Fighter-specific continuations of the requested fighter's up special.
fn up_special_statuses(fighter: i32) -> &'static [i32] {
    match fighter {
        kind::LINK => &[fs::LINK_SPECIAL_HI_HOLD, fs::LINK_SPECIAL_HI_END],
        kind::KIRBY => &[
            fs::KIRBY_SPECIAL_HI2,
            fs::KIRBY_SPECIAL_HI3,
            fs::KIRBY_SPECIAL_HI4,
        ],
        kind::FOX => &[
            fs::FOX_SPECIAL_HI_RUSH,
            fs::FOX_SPECIAL_HI_RUSH_END,
            fs::FOX_SPECIAL_HI_BOUND,
        ],
        kind::PIKACHU => &[fs::PIKACHU_SPECIAL_HI_WARP, fs::PIKACHU_SPECIAL_HI_END],
        kind::LUIGI => &[
            fs::LUIGI_SPECIAL_HI_DROP,
            fs::LUIGI_SPECIAL_HI_FALL,
            fs::LUIGI_SPECIAL_HI_LANDING_FALL,
        ],
        kind::NESS => &[
            fs::NESS_SPECIAL_HI_HOLD,
            fs::NESS_SPECIAL_HI_END,
            fs::NESS_SPECIAL_HI_ATTACK,
            fs::NESS_SPECIAL_HI_REFLECT,
            fs::NESS_SPECIAL_HI_AGAIN,
        ],
        kind::CAPTAIN_FALCON => &[fs::CAPTAIN_SPECIAL_HI_CLING, fs::CAPTAIN_SPECIAL_HI_THROW],
        kind::PEACH | kind::DAISY => &[
            fs::PEACH_SPECIAL_HI_FALL,
            fs::PEACH_SPECIAL_HI_AIR_END,
            fs::PEACH_SPECIAL_HI_LANDING,
        ],
        kind::BOWSER => &[fs::KOOPA_SPECIAL_HI_G, fs::KOOPA_SPECIAL_HI_A],
        kind::SHEIK => &[fs::SHEIK_SPECIAL_HI_MOVE, fs::SHEIK_SPECIAL_HI_END],
        kind::ZELDA => &[fs::ZELDA_SPECIAL_HI_2, fs::ZELDA_SPECIAL_HI_3],
        kind::FALCO => &[
            fs::FALCO_SPECIAL_HI_RUSH,
            fs::FALCO_SPECIAL_HI_RUSH_END,
            fs::FALCO_SPECIAL_HI_BOUND,
        ],
        kind::GANONDORF => &[fs::GANON_SPECIAL_HI_CLING, fs::GANON_SPECIAL_HI_THROW],
        kind::MEWTWO => &[fs::MEWTWO_SPECIAL_HI_2, fs::MEWTWO_SPECIAL_HI_3],
        kind::ROY | kind::CHROM => &[
            fs::ROY_SPECIAL_HI_2,
            fs::ROY_SPECIAL_HI_3,
            fs::ROY_SPECIAL_HI_4,
        ],
        kind::MR_GAME_AND_WATCH => &[
            fs::GAMEWATCH_SPECIAL_HI_FALL,
            fs::GAMEWATCH_SPECIAL_HI_CLOSE,
        ],
        kind::META_KNIGHT => &[fs::METAKNIGHT_SPECIAL_HI_LOOP],
        kind::PIT | kind::DARK_PIT => &[fs::PIT_SPECIAL_HI_RUSH, fs::PIT_SPECIAL_HI_RUSH_END],
        kind::WARIO => &[fs::WARIO_SPECIAL_HI_JUMP],
        kind::SNAKE => &[fs::SNAKE_SPECIAL_HI_HANG, fs::SNAKE_SPECIAL_HI_CUT],
        kind::IKE => &[
            fs::IKE_SPECIAL_HI_2,
            fs::IKE_SPECIAL_HI_3,
            fs::IKE_SPECIAL_HI_4,
        ],
        kind::DIDDY_KONG => &[
            fs::DIDDY_SPECIAL_HI_CHARGE,
            fs::DIDDY_SPECIAL_HI_UPPER,
            fs::DIDDY_SPECIAL_HI_HIT_CEIL,
            fs::DIDDY_SPECIAL_HI_FALL_ROLL,
        ],
        kind::LUCAS => &[
            fs::LUCAS_SPECIAL_HI_HOLD,
            fs::LUCAS_SPECIAL_HI_END,
            fs::LUCAS_SPECIAL_HI_ATTACK,
            fs::LUCAS_SPECIAL_HI_REFLECT,
            fs::LUCAS_SPECIAL_HI_AGAIN,
        ],
        kind::SONIC => &[fs::SONIC_SPECIAL_HI_JUMP],
        kind::KING_DEDEDE => &[
            fs::DEDEDE_SPECIAL_HI_JUMP,
            fs::DEDEDE_SPECIAL_HI_LANDING,
            fs::DEDEDE_SPECIAL_HI_HIT,
            fs::DEDEDE_SPECIAL_HI_FAILURE,
            fs::DEDEDE_SPECIAL_HI_TURN,
        ],
        kind::OLIMAR => &[
            fs::PIKMIN_SPECIAL_HI_WAIT,
            fs::PIKMIN_SPECIAL_HI_LANDING,
            fs::PIKMIN_SPECIAL_HI_END,
        ],
        kind::LUCARIO => &[
            fs::LUCARIO_SPECIAL_HI_RUSH,
            fs::LUCARIO_SPECIAL_HI_RUSH_END,
            fs::LUCARIO_SPECIAL_HI_BOUND,
        ],
        kind::ROB => &[
            fs::ROBOT_SPECIAL_HI_KEEP,
            fs::ROBOT_SPECIAL_HI_ATTACK,
            fs::ROBOT_SPECIAL_HI_ITEM_THROW,
            fs::ROBOT_SPECIAL_HI_ITEM_SHOOT_AIR,
        ],
        kind::WOLF => &[
            fs::WOLF_SPECIAL_HI_RUSH,
            fs::WOLF_SPECIAL_HI_RUSH_END,
            fs::WOLF_SPECIAL_HI_BOUND,
        ],
        kind::VILLAGER => &[
            fs::MURABITO_SPECIAL_HI_WAIT,
            fs::MURABITO_SPECIAL_HI_FLAP,
            fs::MURABITO_SPECIAL_HI_TURN,
            fs::MURABITO_SPECIAL_HI_LANDING,
            fs::MURABITO_SPECIAL_HI_END,
            fs::MURABITO_SPECIAL_HI_DETACH,
            fs::MURABITO_SPECIAL_HI_BURST,
        ],
        kind::MEGA_MAN => &[fs::ROCKMAN_SPECIAL_HI_JUMP],
        kind::WII_FIT_TRAINER => &[fs::WIIFIT_SPECIAL_HI_JUMP, fs::WIIFIT_SPECIAL_HI_END],
        kind::ROSALINA_AND_LUMA => &[fs::ROSETTA_SPECIAL_HI_JUMP, fs::ROSETTA_SPECIAL_HI_END],
        kind::LITTLE_MAC => &[
            fs::LITTLEMAC_SPECIAL_HI_START,
            fs::LITTLEMAC_SPECIAL_HI_JUMP,
        ],
        kind::GRENINJA => &[fs::GEKKOUGA_SPECIAL_HI_LOOP, fs::GEKKOUGA_SPECIAL_HI_END],
        kind::PALUTENA => &[fs::PALUTENA_SPECIAL_HI_2, fs::PALUTENA_SPECIAL_HI_3],
        kind::PAC_MAN => &[fs::PACMAN_SPECIAL_HI_LOOP, fs::PACMAN_SPECIAL_HI_END],
        kind::ROBIN => &[fs::REFLET_SPECIAL_HI_2, fs::REFLET_SPECIAL_HI_FAIL],
        kind::SHULK => &[fs::SHULK_SPECIAL_HI_ADD],
        kind::BOWSER_JR => &[
            fs::KOOPAJR_SPECIAL_HI_SHOOT,
            fs::KOOPAJR_SPECIAL_HI_FALL,
            fs::KOOPAJR_SPECIAL_HI_ATTACK,
            fs::KOOPAJR_SPECIAL_HI_ESCAPE,
            fs::KOOPAJR_SPECIAL_HI_LANDING,
        ],
        kind::DUCK_HUNT => &[fs::DUCKHUNT_SPECIAL_HI_FLY, fs::DUCKHUNT_SPECIAL_HI_END],
        kind::RYU | kind::KEN => &[
            fs::RYU_SPECIAL_HI_JUMP,
            fs::RYU_SPECIAL_HI_FALL,
            fs::RYU_SPECIAL_HI_LANDING,
            fs::RYU_SPECIAL_HI_COMMAND,
        ],
        kind::CLOUD => &[
            fs::CLOUD_SPECIAL_HI2,
            fs::CLOUD_SPECIAL_HI2_FALL,
            fs::CLOUD_SPECIAL_HI2_LANDING,
        ],
        kind::BAYONETTA => &[fs::BAYONETTA_SPECIAL_HI_JUMP],
        kind::INKLING => &[
            fs::INKLING_SPECIAL_HI_JUMP,
            fs::INKLING_SPECIAL_HI_ROT,
            fs::INKLING_SPECIAL_HI_STOP_CEIL,
            fs::INKLING_SPECIAL_HI_FALL,
        ],
        kind::RIDLEY => &[
            fs::RIDLEY_SPECIAL_HI_HOVER,
            fs::RIDLEY_SPECIAL_HI_CHARGE_START,
            fs::RIDLEY_SPECIAL_HI_CHARGE_F,
            fs::RIDLEY_SPECIAL_HI_CHARGE_HI,
            fs::RIDLEY_SPECIAL_HI_STOP_CEIL,
            fs::RIDLEY_SPECIAL_HI_STOP_WALL,
            fs::RIDLEY_SPECIAL_HI_LANDING,
            fs::RIDLEY_SPECIAL_HI_END,
        ],
        kind::KING_K_ROOL => &[
            fs::KROOL_SPECIAL_HI_START,
            fs::KROOL_SPECIAL_HI,
            fs::KROOL_SPECIAL_HI_AIR_END,
            fs::KROOL_SPECIAL_HI_FALL,
            fs::KROOL_SPECIAL_HI_LANDING,
        ],
        kind::INCINEROAR => &[
            fs::GAOGAEN_SPECIAL_HI_TURN,
            fs::GAOGAEN_SPECIAL_HI_FALL,
            fs::GAOGAEN_SPECIAL_HI_LOOP,
            fs::GAOGAEN_SPECIAL_HI_END,
            fs::GAOGAEN_SPECIAL_HI_BOUND,
        ],
        kind::MII_BRAWLER => &[
            fs::MIIFIGHTER_SPECIAL_HI1_2,
            fs::MIIFIGHTER_SPECIAL_HI1_3,
            fs::MIIFIGHTER_SPECIAL_HI1_4,
            fs::MIIFIGHTER_SPECIAL_HI2_ATTACK,
            fs::MIIFIGHTER_SPECIAL_HI2_END,
        ],
        kind::MII_SWORDFIGHTER => &[
            fs::MIISWORDSMAN_SPECIAL_HI1_JUMP,
            fs::MIISWORDSMAN_SPECIAL_HI1_LOOP,
            fs::MIISWORDSMAN_SPECIAL_HI1_END,
            fs::MIISWORDSMAN_SPECIAL_HI2_RUSH,
            fs::MIISWORDSMAN_SPECIAL_HI2_RUSH_END,
            fs::MIISWORDSMAN_SPECIAL_HI2_BOUND,
            fs::MIISWORDSMAN_SPECIAL_HI3_HOLD,
            fs::MIISWORDSMAN_SPECIAL_HI3_END,
        ],
        kind::MII_GUNNER => &[
            fs::MIIGUNNER_SPECIAL_HI2_JUMP,
            fs::MIIGUNNER_SPECIAL_HI3_RUSH,
            fs::MIIGUNNER_SPECIAL_HI3_RUSH_END,
        ],
        kind::ICE_CLIMBERS_POPO | kind::ICE_CLIMBERS_NANA => &[
            fs::POPO_SPECIAL_HI_FAIL,
            fs::POPO_SPECIAL_HI_JUMP_PRE,
            fs::POPO_SPECIAL_HI_PARTNER,
            fs::POPO_SPECIAL_HI_JUMP_PARTNER,
            fs::POPO_SPECIAL_HI_JUMP,
            fs::POPO_SPECIAL_HI_CLIFF_COMP_PARTNER,
            fs::POPO_SPECIAL_HI_CLIFF_PULL_PARTNER,
            fs::POPO_SPECIAL_HI_CLIFF_COMP,
        ],
        kind::MII_ENEMY_F => &[
            fs::MIIENEMYF_SPECIAL_HI2_2,
            fs::MIIENEMYF_SPECIAL_HI2_3,
            fs::MIIENEMYF_SPECIAL_HI2_4,
            fs::MIIENEMYF_SPECIAL_HI3_ATTACK,
            fs::MIIENEMYF_SPECIAL_HI3_END,
        ],
        kind::MII_ENEMY_S => &[
            fs::MIIENEMYS_SPECIAL_HI1_HOLD,
            fs::MIIENEMYS_SPECIAL_HI1_END,
            fs::MIIENEMYS_SPECIAL_HI2_RUSH,
            fs::MIIENEMYS_SPECIAL_HI2_BOUND,
            fs::MIIENEMYS_SPECIAL_HI3_LOOP,
            fs::MIIENEMYS_SPECIAL_HI3_END,
        ],
        kind::MII_ENEMY_G => &[
            fs::MIIENEMYG_SPECIAL_HI1_JUMP,
            fs::MIIENEMYG_SPECIAL_HI2_FAIL,
            fs::MIIENEMYG_SPECIAL_HI3_RUSH,
            fs::MIIENEMYG_SPECIAL_HI3_RUSH_END,
        ],
        kind::PIRANHA_PLANT => &[fs::PACKUN_SPECIAL_HI_END, fs::PACKUN_SPECIAL_HI_LANDING],
        kind::JOKER => &[
            fs::JACK_SPECIAL_HI_PULL,
            fs::JACK_SPECIAL_HI_PICKUP,
            fs::JACK_SPECIAL_HI_THROW,
            fs::JACK_SPECIAL_HI_CUT,
            fs::JACK_SPECIAL_HI2_RUSH,
            fs::JACK_SPECIAL_HI2_END,
        ],
        kind::HERO => &[fs::BRAVE_SPECIAL_HI_HOLD, fs::BRAVE_SPECIAL_HI_JUMP],
        kind::BANJO_AND_KAZOOIE => &[fs::BUDDY_SPECIAL_HI_JUMP],
        kind::TERRY => &[
            fs::DOLLY_SPECIAL_HI_JUMP,
            fs::DOLLY_SPECIAL_HI_FALL,
            fs::DOLLY_SPECIAL_HI_LANDING,
            fs::DOLLY_SPECIAL_HI_COMMAND,
        ],
        kind::BYLETH => &[
            fs::MASTER_SPECIAL_HI_HIT,
            fs::MASTER_SPECIAL_HI_OVERTAKE,
            fs::MASTER_SPECIAL_HI_WALL_JUMP,
            fs::MASTER_SPECIAL_HI_FAIL,
        ],
        kind::MIN_MIN => &[
            fs::TANTAN_SPECIAL_HI_GROUND,
            fs::TANTAN_SPECIAL_HI_GROUND_JUMP,
            fs::TANTAN_SPECIAL_HI_GROUND_END,
            fs::TANTAN_SPECIAL_HI_AIR,
            fs::TANTAN_SPECIAL_HI_AIR_REACH,
            fs::TANTAN_SPECIAL_HI_AIR_END,
        ],
        kind::STEVE => &[
            fs::PICKEL_SPECIAL_HI_JUMP,
            fs::PICKEL_SPECIAL_HI_WAIT,
            fs::PICKEL_SPECIAL_HI_GLIDING,
            fs::PICKEL_SPECIAL_HI_LANDING,
            fs::PICKEL_SPECIAL_HI_FALL,
            fs::PICKEL_SPECIAL_HI_FALL_SPECIAL,
        ],
        kind::SEPHIROTH => &[
            fs::EDGE_SPECIAL_HI_RUSH,
            fs::EDGE_SPECIAL_HI_CHARGED_RUSH,
            fs::EDGE_SPECIAL_HI_LANDING,
            fs::EDGE_SPECIAL_HI_END,
        ],
        kind::PYRA => &[
            fs::EFLAME_SPECIAL_HI_JUMP,
            fs::EFLAME_SPECIAL_HI_LOOP,
            fs::EFLAME_SPECIAL_HI_END,
        ],
        kind::MYTHRA => &[
            fs::ELIGHT_SPECIAL_HI_JUMP,
            fs::ELIGHT_SPECIAL_HI_ATTACK1,
            fs::ELIGHT_SPECIAL_HI_ATTACK2,
            fs::ELIGHT_SPECIAL_HI_FINISH,
        ],
        kind::KAZUYA => &[fs::DEMON_SPECIAL_HI_RISE, fs::DEMON_SPECIAL_HI_FALL],
        _ => &[],
    }
}
