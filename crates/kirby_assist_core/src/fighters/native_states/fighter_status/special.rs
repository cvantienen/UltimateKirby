//! Fighter-specific status IDs verified against the pinned native constant table.
//! The fighter prefix matters because the same number can mean different states.

/// Bayonetta's up special jump phase status.
pub const BAYONETTA_SPECIAL_HI_JUMP: i32 = 0x1ed;
/// Hero's up special charge hold status.
pub const BRAVE_SPECIAL_HI_HOLD: i32 = 0x1eb;
/// Hero's up special jump phase status.
pub const BRAVE_SPECIAL_HI_JUMP: i32 = 0x1ec;
/// Banjo & Kazooie's up special jump phase status.
pub const BUDDY_SPECIAL_HI_JUMP: i32 = 0x1f2;
/// Captain Falcon's up special command-grab cling status.
pub const CAPTAIN_SPECIAL_HI_CLING: i32 = 0x1e3;
/// Captain Falcon's up special command-grab throw status.
pub const CAPTAIN_SPECIAL_HI_THROW: i32 = 0x1e4;
/// Cloud's up special variant 2 status.
pub const CLOUD_SPECIAL_HI2: i32 = 0x1e3;
/// Cloud's up special variant 2 fall phase status.
pub const CLOUD_SPECIAL_HI2_FALL: i32 = 0x1e4;
/// Cloud's up special variant 2 landing phase status.
pub const CLOUD_SPECIAL_HI2_LANDING: i32 = 0x1e5;
/// King Dedede's up special failed recovery status.
pub const DEDEDE_SPECIAL_HI_FAILURE: i32 = 0x1f9;
/// King Dedede's up special hit phase status.
pub const DEDEDE_SPECIAL_HI_HIT: i32 = 0x1f8;
/// King Dedede's up special jump phase status.
pub const DEDEDE_SPECIAL_HI_JUMP: i32 = 0x1f6;
/// King Dedede's up special landing phase status.
pub const DEDEDE_SPECIAL_HI_LANDING: i32 = 0x1f7;
/// King Dedede's up special turnaround phase status.
pub const DEDEDE_SPECIAL_HI_TURN: i32 = 0x1fa;
/// Kazuya's up special fall phase status.
pub const DEMON_SPECIAL_HI_FALL: i32 = 0x20c;
/// Kazuya's up special rising phase status.
pub const DEMON_SPECIAL_HI_RISE: i32 = 0x20b;
/// Diddy Kong's up special charge phase status.
pub const DIDDY_SPECIAL_HI_CHARGE: i32 = 0x1f0;
/// Diddy Kong's up special rolling fall status.
pub const DIDDY_SPECIAL_HI_FALL_ROLL: i32 = 0x1f5;
/// Diddy Kong's up special hit phase ceiling collision status.
pub const DIDDY_SPECIAL_HI_HIT_CEIL: i32 = 0x1f4;
/// Diddy Kong's up special upper status.
pub const DIDDY_SPECIAL_HI_UPPER: i32 = 0x1f2;
/// Terry's up special command status.
pub const DOLLY_SPECIAL_HI_COMMAND: i32 = 0x1f5;
/// Terry's up special fall phase status.
pub const DOLLY_SPECIAL_HI_FALL: i32 = 0x1f3;
/// Terry's up special jump phase status.
pub const DOLLY_SPECIAL_HI_JUMP: i32 = 0x1f2;
/// Terry's up special landing phase status.
pub const DOLLY_SPECIAL_HI_LANDING: i32 = 0x1f4;
/// Duck Hunt's up special ending status.
pub const DUCKHUNT_SPECIAL_HI_END: i32 = 0x1e2;
/// Duck Hunt's up special flight phase status.
pub const DUCKHUNT_SPECIAL_HI_FLY: i32 = 0x1e1;
/// Sephiroth's up special fully charged rush status.
pub const EDGE_SPECIAL_HI_CHARGED_RUSH: i32 = 0x1eb;
/// Sephiroth's up special ending status.
pub const EDGE_SPECIAL_HI_END: i32 = 0x1ed;
/// Sephiroth's up special landing phase status.
pub const EDGE_SPECIAL_HI_LANDING: i32 = 0x1ec;
/// Sephiroth's up special rush phase status.
pub const EDGE_SPECIAL_HI_RUSH: i32 = 0x1ea;
/// Pyra's up special ending status.
pub const EFLAME_SPECIAL_HI_END: i32 = 0x1ed;
/// Pyra's up special jump phase status.
pub const EFLAME_SPECIAL_HI_JUMP: i32 = 0x1eb;
/// Pyra's up special looping phase status.
pub const EFLAME_SPECIAL_HI_LOOP: i32 = 0x1ec;
/// Mythra's up special attack1 status.
pub const ELIGHT_SPECIAL_HI_ATTACK1: i32 = 0x1ec;
/// Mythra's up special attack2 status.
pub const ELIGHT_SPECIAL_HI_ATTACK2: i32 = 0x1ed;
/// Mythra's up special finisher status.
pub const ELIGHT_SPECIAL_HI_FINISH: i32 = 0x1ee;
/// Mythra's up special jump phase status.
pub const ELIGHT_SPECIAL_HI_JUMP: i32 = 0x1eb;
/// Falco's up special bounce phase status.
pub const FALCO_SPECIAL_HI_BOUND: i32 = 0x1e4;
/// Falco's up special rush phase status.
pub const FALCO_SPECIAL_HI_RUSH: i32 = 0x1e2;
/// Falco's up special rush ending status.
pub const FALCO_SPECIAL_HI_RUSH_END: i32 = 0x1e3;
/// Fox's up special bounce phase status.
pub const FOX_SPECIAL_HI_BOUND: i32 = 0x1e3;
/// Fox's up special rush phase status.
pub const FOX_SPECIAL_HI_RUSH: i32 = 0x1e1;
/// Fox's up special rush ending status.
pub const FOX_SPECIAL_HI_RUSH_END: i32 = 0x1e2;
/// Mr. Game & Watch's up special close status.
pub const GAMEWATCH_SPECIAL_HI_CLOSE: i32 = 0x1e2;
/// Mr. Game & Watch's up special fall phase status.
pub const GAMEWATCH_SPECIAL_HI_FALL: i32 = 0x1e1;
/// Ganondorf's up special command-grab cling status.
pub const GANON_SPECIAL_HI_CLING: i32 = 0x1e6;
/// Ganondorf's up special command-grab throw status.
pub const GANON_SPECIAL_HI_THROW: i32 = 0x1e7;
/// Incineroar's up special bounce phase status.
pub const GAOGAEN_SPECIAL_HI_BOUND: i32 = 0x1ea;
/// Incineroar's up special ending status.
pub const GAOGAEN_SPECIAL_HI_END: i32 = 0x1e9;
/// Incineroar's up special fall phase status.
pub const GAOGAEN_SPECIAL_HI_FALL: i32 = 0x1e7;
/// Incineroar's up special looping phase status.
pub const GAOGAEN_SPECIAL_HI_LOOP: i32 = 0x1e8;
/// Incineroar's up special turnaround phase status.
pub const GAOGAEN_SPECIAL_HI_TURN: i32 = 0x1e6;
/// Greninja's up special ending status.
pub const GEKKOUGA_SPECIAL_HI_END: i32 = 0x1e9;
/// Greninja's up special looping phase status.
pub const GEKKOUGA_SPECIAL_HI_LOOP: i32 = 0x1e7;
/// Ike's up special phase 2 status.
pub const IKE_SPECIAL_HI_2: i32 = 0x1e9;
/// Ike's up special phase 3 status.
pub const IKE_SPECIAL_HI_3: i32 = 0x1ea;
/// Ike's up special phase 4 status.
pub const IKE_SPECIAL_HI_4: i32 = 0x1eb;
/// Inkling's up special fall phase status.
pub const INKLING_SPECIAL_HI_FALL: i32 = 0x1ee;
/// Inkling's up special jump phase status.
pub const INKLING_SPECIAL_HI_JUMP: i32 = 0x1eb;
/// Inkling's up special rotation phase status.
pub const INKLING_SPECIAL_HI_ROT: i32 = 0x1ec;
/// Inkling's up special ceiling collision status.
pub const INKLING_SPECIAL_HI_STOP_CEIL: i32 = 0x1ed;
/// Joker's up special variant 2 ending status.
pub const JACK_SPECIAL_HI2_END: i32 = 0x1f4;
/// Joker's up special variant 2 rush phase status.
pub const JACK_SPECIAL_HI2_RUSH: i32 = 0x1f3;
/// Joker's up special cut status.
pub const JACK_SPECIAL_HI_CUT: i32 = 0x1f2;
/// Joker's up special pickup status.
pub const JACK_SPECIAL_HI_PICKUP: i32 = 0x1f0;
/// Joker's up special pull status.
pub const JACK_SPECIAL_HI_PULL: i32 = 0x1ef;
/// Joker's up special command-grab throw status.
pub const JACK_SPECIAL_HI_THROW: i32 = 0x1f1;
/// Kirby's up special variant 2 status.
pub const KIRBY_SPECIAL_HI2: i32 = 0x1fc;
/// Kirby's up special variant 3 status.
pub const KIRBY_SPECIAL_HI3: i32 = 0x1fd;
/// Kirby's up special variant 4 status.
pub const KIRBY_SPECIAL_HI4: i32 = 0x1fe;
/// Bowser Jr.'s up special attack phase status.
pub const KOOPAJR_SPECIAL_HI_ATTACK: i32 = 0x1e9;
/// Bowser Jr.'s up special escape status.
pub const KOOPAJR_SPECIAL_HI_ESCAPE: i32 = 0x1ea;
/// Bowser Jr.'s up special fall phase status.
pub const KOOPAJR_SPECIAL_HI_FALL: i32 = 0x1e8;
/// Bowser Jr.'s up special landing phase status.
pub const KOOPAJR_SPECIAL_HI_LANDING: i32 = 0x1ec;
/// Bowser Jr.'s up special release phase status.
pub const KOOPAJR_SPECIAL_HI_SHOOT: i32 = 0x1e7;
/// Bowser's up special airborne status.
pub const KOOPA_SPECIAL_HI_A: i32 = 0x1e2;
/// Bowser's up special grounded status.
pub const KOOPA_SPECIAL_HI_G: i32 = 0x1e1;
/// King K. Rool's up special status.
pub const KROOL_SPECIAL_HI: i32 = 0x1eb;
/// King K. Rool's up special aerial ending status.
pub const KROOL_SPECIAL_HI_AIR_END: i32 = 0x1ec;
/// King K. Rool's up special fall phase status.
pub const KROOL_SPECIAL_HI_FALL: i32 = 0x1ed;
/// King K. Rool's up special landing phase status.
pub const KROOL_SPECIAL_HI_LANDING: i32 = 0x1ee;
/// King K. Rool's up special startup status.
pub const KROOL_SPECIAL_HI_START: i32 = 0x1ea;
/// Link's up special ending status.
pub const LINK_SPECIAL_HI_END: i32 = 0x1e3;
/// Link's up special charge hold status.
pub const LINK_SPECIAL_HI_HOLD: i32 = 0x1e2;
/// Little Mac's up special jump phase status.
pub const LITTLEMAC_SPECIAL_HI_JUMP: i32 = 0x1ed;
/// Little Mac's up special startup status.
pub const LITTLEMAC_SPECIAL_HI_START: i32 = 0x1ec;
/// Lucario's up special bounce phase status.
pub const LUCARIO_SPECIAL_HI_BOUND: i32 = 0x1e8;
/// Lucario's up special rush phase status.
pub const LUCARIO_SPECIAL_HI_RUSH: i32 = 0x1e6;
/// Lucario's up special rush ending status.
pub const LUCARIO_SPECIAL_HI_RUSH_END: i32 = 0x1e7;
/// Lucas's up special again status.
pub const LUCAS_SPECIAL_HI_AGAIN: i32 = 0x1e8;
/// Lucas's up special attack phase status.
pub const LUCAS_SPECIAL_HI_ATTACK: i32 = 0x1e6;
/// Lucas's up special ending status.
pub const LUCAS_SPECIAL_HI_END: i32 = 0x1e5;
/// Lucas's up special charge hold status.
pub const LUCAS_SPECIAL_HI_HOLD: i32 = 0x1e4;
/// Lucas's up special reflect phase status.
pub const LUCAS_SPECIAL_HI_REFLECT: i32 = 0x1e7;
/// Luigi's up special drop status.
pub const LUIGI_SPECIAL_HI_DROP: i32 = 0x1e6;
/// Luigi's up special fall phase status.
pub const LUIGI_SPECIAL_HI_FALL: i32 = 0x1e7;
/// Luigi's up special landing phase fall phase status.
pub const LUIGI_SPECIAL_HI_LANDING_FALL: i32 = 0x1e8;
/// Byleth's up special failed phase status.
pub const MASTER_SPECIAL_HI_FAIL: i32 = 0x1ed;
/// Byleth's up special hit phase status.
pub const MASTER_SPECIAL_HI_HIT: i32 = 0x1ea;
/// Byleth's up special overtake status.
pub const MASTER_SPECIAL_HI_OVERTAKE: i32 = 0x1eb;
/// Byleth's up special wall jump phase status.
pub const MASTER_SPECIAL_HI_WALL_JUMP: i32 = 0x1ec;
/// Meta Knight's up special looping phase status.
pub const METAKNIGHT_SPECIAL_HI_LOOP: i32 = 0x1e8;
/// Mewtwo's up special phase 2 status.
pub const MEWTWO_SPECIAL_HI_2: i32 = 0x1e6;
/// Mewtwo's up special phase 3 status.
pub const MEWTWO_SPECIAL_HI_3: i32 = 0x1e7;
/// Mii Brawler enemy's up special variant 2 phase 2 status.
pub const MIIENEMYF_SPECIAL_HI2_2: i32 = 0x1ee;
/// Mii Brawler enemy's up special variant 2 phase 3 status.
pub const MIIENEMYF_SPECIAL_HI2_3: i32 = 0x1ef;
/// Mii Brawler enemy's up special variant 2 phase 4 status.
pub const MIIENEMYF_SPECIAL_HI2_4: i32 = 0x1f0;
/// Mii Brawler enemy's up special variant 3 attack phase status.
pub const MIIENEMYF_SPECIAL_HI3_ATTACK: i32 = 0x1f1;
/// Mii Brawler enemy's up special variant 3 ending status.
pub const MIIENEMYF_SPECIAL_HI3_END: i32 = 0x1f2;
/// Mii Gunner enemy's up special variant 1 jump phase status.
pub const MIIENEMYG_SPECIAL_HI1_JUMP: i32 = 0x1ed;
/// Mii Gunner enemy's up special variant 2 failed phase status.
pub const MIIENEMYG_SPECIAL_HI2_FAIL: i32 = 0x1ee;
/// Mii Gunner enemy's up special variant 3 rush phase status.
pub const MIIENEMYG_SPECIAL_HI3_RUSH: i32 = 0x1ef;
/// Mii Gunner enemy's up special variant 3 rush ending status.
pub const MIIENEMYG_SPECIAL_HI3_RUSH_END: i32 = 0x1f0;
/// Mii Swordfighter enemy's up special variant 1 ending status.
pub const MIIENEMYS_SPECIAL_HI1_END: i32 = 0x1ef;
/// Mii Swordfighter enemy's up special variant 1 charge hold status.
pub const MIIENEMYS_SPECIAL_HI1_HOLD: i32 = 0x1ee;
/// Mii Swordfighter enemy's up special variant 2 bounce phase status.
pub const MIIENEMYS_SPECIAL_HI2_BOUND: i32 = 0x1f2;
/// Mii Swordfighter enemy's up special variant 2 rush phase status.
pub const MIIENEMYS_SPECIAL_HI2_RUSH: i32 = 0x1f0;
/// Mii Swordfighter enemy's up special variant 3 ending status.
pub const MIIENEMYS_SPECIAL_HI3_END: i32 = 0x1f5;
/// Mii Swordfighter enemy's up special variant 3 looping phase status.
pub const MIIENEMYS_SPECIAL_HI3_LOOP: i32 = 0x1f4;
/// Mii Brawler's up special variant 1 phase 2 status.
pub const MIIFIGHTER_SPECIAL_HI1_2: i32 = 0x1f4;
/// Mii Brawler's up special variant 1 phase 3 status.
pub const MIIFIGHTER_SPECIAL_HI1_3: i32 = 0x1f5;
/// Mii Brawler's up special variant 1 phase 4 status.
pub const MIIFIGHTER_SPECIAL_HI1_4: i32 = 0x1f6;
/// Mii Brawler's up special variant 2 attack phase status.
pub const MIIFIGHTER_SPECIAL_HI2_ATTACK: i32 = 0x1f7;
/// Mii Brawler's up special variant 2 ending status.
pub const MIIFIGHTER_SPECIAL_HI2_END: i32 = 0x1f8;
/// Mii Gunner's up special variant 2 jump phase status.
pub const MIIGUNNER_SPECIAL_HI2_JUMP: i32 = 0x1ef;
/// Mii Gunner's up special variant 3 rush phase status.
pub const MIIGUNNER_SPECIAL_HI3_RUSH: i32 = 0x1f0;
/// Mii Gunner's up special variant 3 rush ending status.
pub const MIIGUNNER_SPECIAL_HI3_RUSH_END: i32 = 0x1f1;
/// Ness's up special again status.
pub const NESS_SPECIAL_HI_AGAIN: i32 = 0x1e8;
/// Ness's up special attack phase status.
pub const NESS_SPECIAL_HI_ATTACK: i32 = 0x1e6;
/// Ness's up special ending status.
pub const NESS_SPECIAL_HI_END: i32 = 0x1e5;
/// Ness's up special charge hold status.
pub const NESS_SPECIAL_HI_HOLD: i32 = 0x1e4;
/// Ness's up special reflect phase status.
pub const NESS_SPECIAL_HI_REFLECT: i32 = 0x1e7;
/// Piranha Plant's up special ending status.
pub const PACKUN_SPECIAL_HI_END: i32 = 0x1ec;
/// Piranha Plant's up special landing phase status.
pub const PACKUN_SPECIAL_HI_LANDING: i32 = 0x1ed;
/// Pac-Man's up special ending status.
pub const PACMAN_SPECIAL_HI_END: i32 = 0x1ed;
/// Pac-Man's up special looping phase status.
pub const PACMAN_SPECIAL_HI_LOOP: i32 = 0x1ec;
/// Palutena's up special phase 2 status.
pub const PALUTENA_SPECIAL_HI_2: i32 = 0x1e1;
/// Palutena's up special phase 3 status.
pub const PALUTENA_SPECIAL_HI_3: i32 = 0x1e2;
/// Peach's up special aerial ending status.
pub const PEACH_SPECIAL_HI_AIR_END: i32 = 0x1e5;
/// Peach's up special fall phase status.
pub const PEACH_SPECIAL_HI_FALL: i32 = 0x1e4;
/// Peach's up special landing phase status.
pub const PEACH_SPECIAL_HI_LANDING: i32 = 0x1e6;
/// Steve's up special fall phase status.
pub const PICKEL_SPECIAL_HI_FALL: i32 = 0x20e;
/// Steve's up special fall phase special status.
pub const PICKEL_SPECIAL_HI_FALL_SPECIAL: i32 = 0x20f;
/// Steve's up special gliding status.
pub const PICKEL_SPECIAL_HI_GLIDING: i32 = 0x20c;
/// Steve's up special jump phase status.
pub const PICKEL_SPECIAL_HI_JUMP: i32 = 0x20a;
/// Steve's up special landing phase status.
pub const PICKEL_SPECIAL_HI_LANDING: i32 = 0x20d;
/// Steve's up special wait phase status.
pub const PICKEL_SPECIAL_HI_WAIT: i32 = 0x20b;
/// Pikachu's up special ending status.
pub const PIKACHU_SPECIAL_HI_END: i32 = 0x1e2;
/// Pikachu's up special warp status.
pub const PIKACHU_SPECIAL_HI_WARP: i32 = 0x1e1;
/// Olimar's up special ending status.
pub const PIKMIN_SPECIAL_HI_END: i32 = 0x1e7;
/// Olimar's up special landing phase status.
pub const PIKMIN_SPECIAL_HI_LANDING: i32 = 0x1e6;
/// Olimar's up special wait phase status.
pub const PIKMIN_SPECIAL_HI_WAIT: i32 = 0x1e5;
/// Pit's up special rush phase status.
pub const PIT_SPECIAL_HI_RUSH: i32 = 0x1e7;
/// Pit's up special rush ending status.
pub const PIT_SPECIAL_HI_RUSH_END: i32 = 0x1e8;
/// Robin's up special phase 2 status.
pub const REFLET_SPECIAL_HI_2: i32 = 0x1e8;
/// Robin's up special failed phase status.
pub const REFLET_SPECIAL_HI_FAIL: i32 = 0x1e9;
/// R.O.B.'s up special attack phase status.
pub const ROBOT_SPECIAL_HI_ATTACK: i32 = 0x1e4;
/// R.O.B.'s up special item release phase aerial status.
pub const ROBOT_SPECIAL_HI_ITEM_SHOOT_AIR: i32 = 0x1e6;
/// R.O.B.'s up special item command-grab throw status.
pub const ROBOT_SPECIAL_HI_ITEM_THROW: i32 = 0x1e5;
/// R.O.B.'s up special keep status.
pub const ROBOT_SPECIAL_HI_KEEP: i32 = 0x1e3;
/// Mega Man's up special jump phase status.
pub const ROCKMAN_SPECIAL_HI_JUMP: i32 = 0x1e2;
/// Rosalina & Luma's up special ending status.
pub const ROSETTA_SPECIAL_HI_END: i32 = 0x1e5;
/// Rosalina & Luma's up special jump phase status.
pub const ROSETTA_SPECIAL_HI_JUMP: i32 = 0x1e4;
/// Roy's up special phase 2 status.
pub const ROY_SPECIAL_HI_2: i32 = 0x1ea;
/// Roy's up special phase 3 status.
pub const ROY_SPECIAL_HI_3: i32 = 0x1eb;
/// Roy's up special phase 4 status.
pub const ROY_SPECIAL_HI_4: i32 = 0x1ec;
/// Ryu's up special command status.
pub const RYU_SPECIAL_HI_COMMAND: i32 = 0x1f4;
/// Ryu's up special fall phase status.
pub const RYU_SPECIAL_HI_FALL: i32 = 0x1f1;
/// Ryu's up special jump phase status.
pub const RYU_SPECIAL_HI_JUMP: i32 = 0x1f0;
/// Ryu's up special landing phase status.
pub const RYU_SPECIAL_HI_LANDING: i32 = 0x1f2;
/// Sheik's up special ending status.
pub const SHEIK_SPECIAL_HI_END: i32 = 0x1e8;
/// Sheik's up special movement phase status.
pub const SHEIK_SPECIAL_HI_MOVE: i32 = 0x1e7;
/// Shulk's up special add status.
pub const SHULK_SPECIAL_HI_ADD: i32 = 0x1e5;
/// Snake's up special cut status.
pub const SNAKE_SPECIAL_HI_CUT: i32 = 0x1f5;
/// Snake's up special hang status.
pub const SNAKE_SPECIAL_HI_HANG: i32 = 0x1f4;
/// Sonic's up special jump phase status.
pub const SONIC_SPECIAL_HI_JUMP: i32 = 0x1ef;
/// Min Min's up special aerial status.
pub const TANTAN_SPECIAL_HI_AIR: i32 = 0x1f7;
/// Min Min's up special aerial ending status.
pub const TANTAN_SPECIAL_HI_AIR_END: i32 = 0x1f9;
/// Min Min's up special aerial extended reach status.
pub const TANTAN_SPECIAL_HI_AIR_REACH: i32 = 0x1f8;
/// Min Min's up special ground status.
pub const TANTAN_SPECIAL_HI_GROUND: i32 = 0x1f4;
/// Min Min's up special ground ending status.
pub const TANTAN_SPECIAL_HI_GROUND_END: i32 = 0x1f6;
/// Min Min's up special ground jump phase status.
pub const TANTAN_SPECIAL_HI_GROUND_JUMP: i32 = 0x1f5;
/// Wario's up special jump phase status.
pub const WARIO_SPECIAL_HI_JUMP: i32 = 0x1f9;
/// Wii Fit Trainer's up special ending status.
pub const WIIFIT_SPECIAL_HI_END: i32 = 0x1e9;
/// Wii Fit Trainer's up special jump phase status.
pub const WIIFIT_SPECIAL_HI_JUMP: i32 = 0x1e8;
/// Wolf's up special bounce phase status.
pub const WOLF_SPECIAL_HI_BOUND: i32 = 0x1e3;
/// Wolf's up special rush phase status.
pub const WOLF_SPECIAL_HI_RUSH: i32 = 0x1e1;
/// Wolf's up special rush ending status.
pub const WOLF_SPECIAL_HI_RUSH_END: i32 = 0x1e2;
/// Zelda's up special phase 2 status.
pub const ZELDA_SPECIAL_HI_2: i32 = 0x1e3;
/// Zelda's up special phase 3 status.
pub const ZELDA_SPECIAL_HI_3: i32 = 0x1e4;
/// Mii Swordfighter's up special variant 1 ending status.
pub const MIISWORDSMAN_SPECIAL_HI1_END: i32 = 0x1ef;
/// Mii Swordfighter's up special variant 1 jump phase status.
pub const MIISWORDSMAN_SPECIAL_HI1_JUMP: i32 = 0x1ed;
/// Mii Swordfighter's up special variant 1 looping phase status.
pub const MIISWORDSMAN_SPECIAL_HI1_LOOP: i32 = 0x1ee;
/// Mii Swordfighter's up special variant 2 bounce phase status.
pub const MIISWORDSMAN_SPECIAL_HI2_BOUND: i32 = 0x1f2;
/// Mii Swordfighter's up special variant 2 rush phase status.
pub const MIISWORDSMAN_SPECIAL_HI2_RUSH: i32 = 0x1f0;
/// Mii Swordfighter's up special variant 2 rush ending status.
pub const MIISWORDSMAN_SPECIAL_HI2_RUSH_END: i32 = 0x1f1;
/// Mii Swordfighter's up special variant 3 ending status.
pub const MIISWORDSMAN_SPECIAL_HI3_END: i32 = 0x1f4;
/// Mii Swordfighter's up special variant 3 charge hold status.
pub const MIISWORDSMAN_SPECIAL_HI3_HOLD: i32 = 0x1f3;
/// Villager's up special balloon burst status.
pub const MURABITO_SPECIAL_HI_BURST: i32 = 0x1ef;
/// Villager's up special detachment phase status.
pub const MURABITO_SPECIAL_HI_DETACH: i32 = 0x1ee;
/// Villager's up special ending status.
pub const MURABITO_SPECIAL_HI_END: i32 = 0x1ed;
/// Villager's up special balloon-flap phase status.
pub const MURABITO_SPECIAL_HI_FLAP: i32 = 0x1ea;
/// Villager's up special landing phase status.
pub const MURABITO_SPECIAL_HI_LANDING: i32 = 0x1ec;
/// Villager's up special turnaround phase status.
pub const MURABITO_SPECIAL_HI_TURN: i32 = 0x1eb;
/// Villager's up special wait phase status.
pub const MURABITO_SPECIAL_HI_WAIT: i32 = 0x1e9;
/// Ice Climbers's up special ledge correction status.
pub const POPO_SPECIAL_HI_CLIFF_COMP: i32 = 0x1e9;
/// Ice Climbers's up special partner ledge correction status.
pub const POPO_SPECIAL_HI_CLIFF_COMP_PARTNER: i32 = 0x1e7;
/// Ice Climbers's up special partner ledge pull status.
pub const POPO_SPECIAL_HI_CLIFF_PULL_PARTNER: i32 = 0x1e8;
/// Ice Climbers's up special failed phase status.
pub const POPO_SPECIAL_HI_FAIL: i32 = 0x1e2;
/// Ice Climbers's up special jump phase status.
pub const POPO_SPECIAL_HI_JUMP: i32 = 0x1e6;
/// Ice Climbers's up special partner jump status.
pub const POPO_SPECIAL_HI_JUMP_PARTNER: i32 = 0x1e5;
/// Ice Climbers's up special pre-jump phase status.
pub const POPO_SPECIAL_HI_JUMP_PRE: i32 = 0x1e3;
/// Ice Climbers's up special partner phase status.
pub const POPO_SPECIAL_HI_PARTNER: i32 = 0x1e4;
/// Ridley's up special charge phase f status.
pub const RIDLEY_SPECIAL_HI_CHARGE_F: i32 = 0x1f0;
/// Ridley's up special charge phase hi status.
pub const RIDLEY_SPECIAL_HI_CHARGE_HI: i32 = 0x1f2;
/// Ridley's up special charge startup status.
pub const RIDLEY_SPECIAL_HI_CHARGE_START: i32 = 0x1ef;
/// Ridley's up special ending status.
pub const RIDLEY_SPECIAL_HI_END: i32 = 0x1f7;
/// Ridley's up special hover phase status.
pub const RIDLEY_SPECIAL_HI_HOVER: i32 = 0x1ee;
/// Ridley's up special landing phase status.
pub const RIDLEY_SPECIAL_HI_LANDING: i32 = 0x1f6;
/// Ridley's up special ceiling collision status.
pub const RIDLEY_SPECIAL_HI_STOP_CEIL: i32 = 0x1f4;
/// Ridley's up special wall collision status.
pub const RIDLEY_SPECIAL_HI_STOP_WALL: i32 = 0x1f5;
/// Diddy Kong's up special charge damage reaction status.
pub const DIDDY_SPECIAL_HI_CHARGE_DAMAGE: i32 = 0x1f1;
/// Diddy Kong's up special Rocketbarrel damage reaction status.
pub const DIDDY_SPECIAL_HI_UPPER_DAMAGE: i32 = 0x1f3;
/// Diddy Kong's side special damage fall status.
pub const DIDDY_SPECIAL_S_DAMAGE_FALL: i32 = 0x1ef;
/// Greninja's up special wall-impact damage reaction status.
pub const GEKKOUGA_SPECIAL_HI_WALL_DAMAGE: i32 = 0x1e8;
/// Mr. Game & Watch's down special wait startup status.
pub const GAMEWATCH_SPECIAL_LW_WAIT_START: i32 = 0x1e3;
/// Mr. Game & Watch's down special wait phase status.
pub const GAMEWATCH_SPECIAL_LW_WAIT: i32 = 0x1e4;
/// Mr. Game & Watch's down special capture phase status.
pub const GAMEWATCH_SPECIAL_LW_CATCH: i32 = 0x1e5;
/// Mr. Game & Watch's down special reflect phase status.
pub const GAMEWATCH_SPECIAL_LW_REFLECT: i32 = 0x1e6;
/// Mr. Game & Watch's down special release phase status.
pub const GAMEWATCH_SPECIAL_LW_SHOOT: i32 = 0x1e7;
/// Mr. Game & Watch's down special ending status.
pub const GAMEWATCH_SPECIAL_LW_END: i32 = 0x1e8;
/// Ganondorf's side special capture phase status.
pub const GANON_SPECIAL_S_CATCH: i32 = 0x1e2;
/// Ganondorf's aerial side special capture phase status.
pub const GANON_SPECIAL_AIR_S_CATCH: i32 = 0x1e3;
/// Bowser Jr.'s up special damage ending status.
pub const KOOPAJR_SPECIAL_HI_DAMAGE_END: i32 = 0x1eb;
/// Squirtle's down special swap-out phase status.
pub const PZENIGAME_SPECIAL_LW_OUT: i32 = 0x1e2;
/// Squirtle's down special inactive standby status.
pub const PZENIGAME_SPECIAL_LW_STANDBY: i32 = 0x1e1;
/// Ivysaur's down special swap-out phase status.
pub const PFUSHIGISOU_SPECIAL_LW_OUT: i32 = 0x1e2;
/// Ivysaur's down special inactive standby status.
pub const PFUSHIGISOU_SPECIAL_LW_STANDBY: i32 = 0x1e1;
/// Charizard's down special swap-out phase status.
pub const PLIZARDON_SPECIAL_LW_OUT: i32 = 0x1e2;
/// Charizard's down special inactive standby status.
pub const PLIZARDON_SPECIAL_LW_STANDBY: i32 = 0x1e1;
/// Pyra's down special swap-out phase status.
pub const EFLAME_SPECIAL_LW_OUT: i32 = 0x1e2;
/// Pyra's down special inactive standby status.
pub const EFLAME_SPECIAL_LW_STANDBY: i32 = 0x1e1;
/// Mythra's down special swap-out phase status.
pub const ELIGHT_SPECIAL_LW_OUT: i32 = 0x1e2;
/// Mythra's down special inactive standby status.
pub const ELIGHT_SPECIAL_LW_STANDBY: i32 = 0x1e1;
// In the native table these two endpoints enclose Kirby's inhale animation states.
/// Kirby's neutral special looping phase status.
pub const KIRBY_SPECIAL_N_LOOP: i32 = 0x1e1;
/// Kirby's neutral special spit status.
pub const KIRBY_SPECIAL_N_SPIT: i32 = 0x1f2;
/// Bowser's down special grounded status.
pub const KOOPA_SPECIAL_LW_G: i32 = 0x1e3;
