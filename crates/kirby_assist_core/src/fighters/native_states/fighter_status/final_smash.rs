//! Fighter-specific status IDs verified against the pinned native constant table.
//! The fighter prefix matters because the same number can mean different states.

/// Bayonetta's Final Smash ending status.
pub const BAYONETTA_FINAL_END: i32 = 0x1f0;
/// Bayonetta's Final Smash post-ending phase status.
pub const BAYONETTA_FINAL_END_AFTER: i32 = 0x1f1;
/// Bayonetta's Final Smash cinematic phase 1 status.
pub const BAYONETTA_FINAL_SCENE01: i32 = 0x1ef;
/// Bayonetta's Final Smash startup status.
pub const BAYONETTA_FINAL_START: i32 = 0x1ee;
/// Hero's Final Smash ending status.
pub const BRAVE_FINAL_END: i32 = 0x1fd;
/// Hero's Final Smash ready phase status.
pub const BRAVE_FINAL_READY: i32 = 0x1fb;
/// Hero's Final Smash cinematic phase 1 status.
pub const BRAVE_FINAL_SCENE01: i32 = 0x1fc;
/// Banjo & Kazooie's Final Smash ending status.
pub const BUDDY_FINAL_END: i32 = 0x1fa;
/// Banjo & Kazooie's Final Smash ready phase status.
pub const BUDDY_FINAL_READY: i32 = 0x1f5;
/// Banjo & Kazooie's Final Smash cinematic phase 1 status.
pub const BUDDY_FINAL_SCENE01: i32 = 0x1f6;
/// Banjo & Kazooie's Final Smash cinematic phase 2 status.
pub const BUDDY_FINAL_SCENE02: i32 = 0x1f7;
/// Banjo & Kazooie's Final Smash cinematic phase 3 status.
pub const BUDDY_FINAL_SCENE03: i32 = 0x1f8;
/// Banjo & Kazooie's Final Smash cinematic phase 4 status.
pub const BUDDY_FINAL_SCENE04: i32 = 0x1f9;
/// Captain Falcon's Final Smash ending status.
pub const CAPTAIN_FINAL_END: i32 = 0x1eb;
/// Captain Falcon's Final Smash ride status.
pub const CAPTAIN_FINAL_RIDE: i32 = 0x1e7;
/// Captain Falcon's Final Smash cinematic phase 1 status.
pub const CAPTAIN_FINAL_SCENE01: i32 = 0x1e8;
/// Captain Falcon's Final Smash cinematic phase 2 status.
pub const CAPTAIN_FINAL_SCENE02: i32 = 0x1e9;
/// Captain Falcon's Final Smash cinematic phase 3 status.
pub const CAPTAIN_FINAL_SCENE03: i32 = 0x1ea;
/// King Dedede's Final Smash ending status.
pub const DEDEDE_FINAL_END: i32 = 0x208;
/// King Dedede's Final Smash ready phase status.
pub const DEDEDE_FINAL_READY: i32 = 0x204;
/// King Dedede's Final Smash cinematic phase 1 status.
pub const DEDEDE_FINAL_SCENE01: i32 = 0x205;
/// King Dedede's Final Smash cinematic phase 2 status.
pub const DEDEDE_FINAL_SCENE02: i32 = 0x206;
/// King Dedede's Final Smash cinematic phase 3 status.
pub const DEDEDE_FINAL_SCENE03: i32 = 0x207;
/// Kazuya's Final Smash ending status.
pub const DEMON_FINAL_END: i32 = 0x212;
/// Kazuya's Final Smash ready phase status.
pub const DEMON_FINAL_READY: i32 = 0x210;
/// Kazuya's Final Smash cinematic phase 1 status.
pub const DEMON_FINAL_SCENE01: i32 = 0x211;
/// Donkey Kong's Final Smash attack phase status.
pub const DONKEY_FINAL_ATTACK: i32 = 0x200;
/// Donkey Kong's Final Smash ending status.
pub const DONKEY_FINAL_END: i32 = 0x201;
/// Sephiroth's Final Smash ending status.
pub const EDGE_FINAL_END: i32 = 0x1f2;
/// Sephiroth's Final Smash ready phase status.
pub const EDGE_FINAL_READY: i32 = 0x1f0;
/// Sephiroth's Final Smash cinematic phase 1 status.
pub const EDGE_FINAL_SCENE01: i32 = 0x1f1;
/// Pyra's Final Smash ending status.
pub const EFLAME_FINAL_END: i32 = 0x1e6;
/// Pyra's Final Smash ready phase status.
pub const EFLAME_FINAL_READY: i32 = 0x1e3;
/// Pyra's Final Smash cinematic phase 1 status.
pub const EFLAME_FINAL_SCENE01: i32 = 0x1e4;
/// Pyra's Final Smash cinematic phase 2 status.
pub const EFLAME_FINAL_SCENE02: i32 = 0x1e5;
/// Mythra's Final Smash ending status.
pub const ELIGHT_FINAL_END: i32 = 0x1e6;
/// Mythra's Final Smash ready phase status.
pub const ELIGHT_FINAL_READY: i32 = 0x1e3;
/// Mythra's Final Smash cinematic phase 1 status.
pub const ELIGHT_FINAL_SCENE01: i32 = 0x1e4;
/// Mythra's Final Smash cinematic phase 2 status.
pub const ELIGHT_FINAL_SCENE02: i32 = 0x1e5;
/// Mythra's Final Smash cinematic phase 3 status.
pub const ELIGHT_FINAL_SCENE03: i32 = 0x1ef;
/// Mythra's Final Smash cinematic phase 4 status.
pub const ELIGHT_FINAL_SCENE04: i32 = 0x1f0;
/// Falco's Final Smash ending status.
pub const FALCO_FINAL_END: i32 = 0x1e7;
/// Falco's Final Smash ready phase status.
pub const FALCO_FINAL_READY: i32 = 0x1e5;
/// Falco's Final Smash cinematic phase 1 status.
pub const FALCO_FINAL_SCENE01: i32 = 0x1e6;
/// Fox's Final Smash ending status.
pub const FOX_FINAL_END: i32 = 0x1e9;
/// Fox's Final Smash ready phase status.
pub const FOX_FINAL_READY: i32 = 0x1e7;
/// Fox's Final Smash cinematic phase 1 status.
pub const FOX_FINAL_SCENE01: i32 = 0x1e8;
/// Ganondorf's Final Smash attack phase status.
pub const GANON_FINAL_ATTACK: i32 = 0x1ea;
/// Ganondorf's Final Smash ending status.
pub const GANON_FINAL_END: i32 = 0x1eb;
/// Greninja's Final Smash ending status.
pub const GEKKOUGA_FINAL_END: i32 = 0x1f0;
/// Greninja's Final Smash wait phase status.
pub const GEKKOUGA_FINAL_WAIT: i32 = 0x1ef;
/// Ike's Final Smash attack phase status.
pub const IKE_FINAL_ATTACK: i32 = 0x1ef;
/// Ike's Final Smash ending status.
pub const IKE_FINAL_END: i32 = 0x1f1;
/// Ike's Final Smash fall phase status.
pub const IKE_FINAL_FALL: i32 = 0x1f0;
/// Ike's Final Smash hit phase status.
pub const IKE_FINAL_HIT: i32 = 0x1ed;
/// Ike's Final Smash movement phase status.
pub const IKE_FINAL_MOVE: i32 = 0x1ee;
/// Joker's Final Smash dash ending status.
pub const JACK_FINAL_DASH_END: i32 = 0x1f7;
/// Joker's Final Smash ending status.
pub const JACK_FINAL_END: i32 = 0x1fb;
/// Joker's Final Smash ready phase status.
pub const JACK_FINAL_READY: i32 = 0x1f8;
/// Joker's Final Smash cinematic phase 1 status.
pub const JACK_FINAL_SCENE01: i32 = 0x1f9;
/// Joker's Final Smash cinematic phase 2 status.
pub const JACK_FINAL_SCENE02: i32 = 0x1fa;
/// Joker's Final Smash turn-dash phase status.
pub const JACK_FINAL_TURN_DASH: i32 = 0x1f6;
/// Corrin's Final Smash ending status.
pub const KAMUI_FINAL_END: i32 = 0x1f3;
/// Corrin's Final Smash ready phase status.
pub const KAMUI_FINAL_READY: i32 = 0x1ef;
/// Corrin's Final Smash scene attack phase status.
pub const KAMUI_FINAL_SCENE_ATTACK: i32 = 0x1f1;
/// Corrin's Final Smash scene attack phase wait phase status.
pub const KAMUI_FINAL_SCENE_ATTACK_WAIT: i32 = 0x1f2;
/// Corrin's Final Smash scene entry phase status.
pub const KAMUI_FINAL_SCENE_ENTRY: i32 = 0x1f0;
/// Kirby's Final Smash attack phase status.
pub const KIRBY_FINAL_ATTACK: i32 = 0x203;
/// Kirby's Final Smash calling phase status.
pub const KIRBY_FINAL_CALLING: i32 = 0x201;
/// Kirby's Final Smash descending pot status.
pub const KIRBY_FINAL_DOWN_NABE: i32 = 0x204;
/// Kirby's Final Smash ending status.
pub const KIRBY_FINAL_END: i32 = 0x205;
/// Kirby's Final Smash rising pot status.
pub const KIRBY_FINAL_UP_NABE: i32 = 0x202;
/// Bowser Jr.'s Final Smash draw status.
pub const KOOPAJR_FINAL_DRAW: i32 = 0x1ed;
/// Bowser Jr.'s Final Smash ending status.
pub const KOOPAJR_FINAL_END: i32 = 0x1ee;
/// Bowser's Final Smash ending status.
pub const KOOPA_FINAL_END: i32 = 0x1ea;
/// Link's Final Smash combo status.
pub const LINK_FINAL_COMBO: i32 = 0x1e7;
/// Link's Final Smash dash phase status.
pub const LINK_FINAL_DASH: i32 = 0x1e6;
/// Little Mac's Final Smash attack phase status.
pub const LITTLEMAC_FINAL_ATTACK: i32 = 0x1f2;
/// Little Mac's Final Smash dash phase status.
pub const LITTLEMAC_FINAL_DASH: i32 = 0x1ef;
/// Little Mac's Final Smash dash ending status.
pub const LITTLEMAC_FINAL_DASH_END: i32 = 0x1f0;
/// Little Mac's Final Smash ending status.
pub const LITTLEMAC_FINAL_END: i32 = 0x1f3;
/// Little Mac's Final Smash hit phase status.
pub const LITTLEMAC_FINAL_HIT: i32 = 0x1f1;
/// Lucario's Final Smash attack phase status.
pub const LUCARIO_FINAL_ATTACK: i32 = 0x1ee;
/// Lucario's Final Smash ending status.
pub const LUCARIO_FINAL_END: i32 = 0x1ef;
/// Lucario's Final Smash entry phase status.
pub const LUCARIO_FINAL_ENTRY: i32 = 0x1ec;
/// Lucario's Final Smash charge hold status.
pub const LUCARIO_FINAL_HOLD: i32 = 0x1ed;
/// Lucas's Final Smash attack phase status.
pub const LUCAS_FINAL_ATTACK: i32 = 0x1ec;
/// Luigi's Final Smash ending status.
pub const LUIGI_FINAL_END: i32 = 0x1ec;
/// Luigi's Final Smash failed phase status.
pub const LUIGI_FINAL_FAIL: i32 = 0x1ed;
/// Luigi's Final Smash release phase status.
pub const LUIGI_FINAL_SHOOT: i32 = 0x1eb;
/// Luigi's Final Smash shot preparation status.
pub const LUIGI_FINAL_SHOOT_READY: i32 = 0x1ea;
/// Luigi's Final Smash vacuum phase status.
pub const LUIGI_FINAL_VACUUM: i32 = 0x1e9;
/// Marth's Final Smash dash phase status.
pub const MARTH_FINAL_DASH: i32 = 0x1e8;
/// Marth's Final Smash dash ending status.
pub const MARTH_FINAL_DASH_END: i32 = 0x1e9;
/// Marth's Final Smash ending status.
pub const MARTH_FINAL_END: i32 = 0x1ea;
/// Byleth's Final Smash ending status.
pub const MASTER_FINAL_END: i32 = 0x1f7;
/// Byleth's Final Smash ready phase status.
pub const MASTER_FINAL_READY: i32 = 0x1f3;
/// Byleth's Final Smash cinematic phase 1 status.
pub const MASTER_FINAL_SCENE01: i32 = 0x1f4;
/// Byleth's Final Smash cinematic phase 2 status.
pub const MASTER_FINAL_SCENE02: i32 = 0x1f5;
/// Byleth's Final Smash cinematic phase 3 status.
pub const MASTER_FINAL_SCENE03: i32 = 0x1f6;
/// Meta Knight's Final Smash attack phase status.
pub const METAKNIGHT_FINAL_ATTACK: i32 = 0x1ec;
/// Meta Knight's Final Smash ending status.
pub const METAKNIGHT_FINAL_END: i32 = 0x1ed;
/// Meta Knight's Final Smash hit-confirm wait status.
pub const METAKNIGHT_FINAL_HIT_WAIT: i32 = 0x1e9;
/// Meta Knight's Final Smash jump phase status.
pub const METAKNIGHT_FINAL_JUMP: i32 = 0x1eb;
/// Meta Knight's Final Smash squat status.
pub const METAKNIGHT_FINAL_SQUAT: i32 = 0x1ea;
/// Mewtwo's Final Smash ending status.
pub const MEWTWO_FINAL_END: i32 = 0x1e8;
/// Mii Swordfighter enemy's Final Smash ending status.
pub const MIIENEMYS_FINAL_END: i32 = 0x1f9;
/// Mii Swordfighter enemy's Final Smash charge hold status.
pub const MIIENEMYS_FINAL_HOLD: i32 = 0x1f8;
/// Mii Brawler's Final Smash attack phase status.
pub const MIIFIGHTER_FINAL_ATTACK: i32 = 0x205;
/// Mii Brawler's Final Smash ending status.
pub const MIIFIGHTER_FINAL_END: i32 = 0x206;
/// Mii Brawler's Final Smash hit phase status.
pub const MIIFIGHTER_FINAL_HIT: i32 = 0x203;
/// Mii Brawler's Final Smash movement phase status.
pub const MIIFIGHTER_FINAL_MOVE: i32 = 0x204;
/// Mii Gunner's Final Smash ending status.
pub const MIIGUNNER_FINAL_END: i32 = 0x1f9;
/// Mii Gunner's Final Smash looping phase status.
pub const MIIGUNNER_FINAL_LOOP: i32 = 0x1f8;
/// Mii Swordfighter's Final Smash ending status.
pub const MIISWORDSMAN_FINAL_END: i32 = 0x1f8;
/// Mii Swordfighter's Final Smash charge hold status.
pub const MIISWORDSMAN_FINAL_HOLD: i32 = 0x1f7;
/// Villager's Final Smash cheer status.
pub const MURABITO_FINAL_CHEER: i32 = 0x201;
/// Villager's Final Smash ending status.
pub const MURABITO_FINAL_END: i32 = 0x203;
/// Villager's Final Smash happy status.
pub const MURABITO_FINAL_HAPPY: i32 = 0x202;
/// Villager's Final Smash money status.
pub const MURABITO_FINAL_MONEY: i32 = 0x200;
/// Villager's Final Smash surprise status.
pub const MURABITO_FINAL_SURPRISE: i32 = 0x1ff;
/// Ness's Final Smash attack phase status.
pub const NESS_FINAL_ATTACK: i32 = 0x1ec;
/// Pac-Man's Final Smash ending status.
pub const PACMAN_FINAL_END: i32 = 0x1ef;
/// Pac-Man's Final Smash movement phase status.
pub const PACMAN_FINAL_MOVE: i32 = 0x1ee;
/// Palutena's Final Smash beam status.
pub const PALUTENA_FINAL_BEAM: i32 = 0x1e7;
/// Palutena's Final Smash beam ending status.
pub const PALUTENA_FINAL_BEAM_END: i32 = 0x1e8;
/// Palutena's Final Smash beam startup status.
pub const PALUTENA_FINAL_BEAM_START: i32 = 0x1e6;
/// Palutena's Final Smash wait phase status.
pub const PALUTENA_FINAL_WAIT: i32 = 0x1e5;
/// Steve's Final Smash ending status.
pub const PICKEL_FINAL_END: i32 = 0x21a;
/// Steve's Final Smash ready phase status.
pub const PICKEL_FINAL_READY: i32 = 0x218;
/// Steve's Final Smash cinematic phase 1 status.
pub const PICKEL_FINAL_SCENE01: i32 = 0x219;
/// Olimar's Final Smash ending status.
pub const PIKMIN_FINAL_END: i32 = 0x1e4;
/// Olimar's Final Smash fall phase status.
pub const PIKMIN_FINAL_FALL: i32 = 0x1e3;
/// Olimar's Final Smash flight phase status.
pub const PIKMIN_FINAL_FLY: i32 = 0x1e1;
/// Olimar's Final Smash wait phase status.
pub const PIKMIN_FINAL_WAIT: i32 = 0x1e2;
/// Pit's Final Smash attack phase status.
pub const PIT_FINAL_ATTACK: i32 = 0x1ec;
/// Pit's Final Smash ending status.
pub const PIT_FINAL_END: i32 = 0x1ed;
/// Pit's Final Smash wait phase status.
pub const PIT_FINAL_WAIT: i32 = 0x1eb;
/// Ice Climbers's Final Smash hang status.
pub const POPO_FINAL_HANG: i32 = 0x1ee;
/// Ice Climbers's Final Smash partner phase status.
pub const POPO_FINAL_PARTNER: i32 = 0x1ed;
/// Jigglypuff's Final Smash ending status.
pub const PURIN_FINAL_END: i32 = 0x1e9;
/// Jigglypuff's Final Smash wait phase status.
pub const PURIN_FINAL_WAIT: i32 = 0x1e8;
/// R.O.B.'s Final Smash ending status.
pub const ROBOT_FINAL_END: i32 = 0x1ea;
/// R.O.B.'s Final Smash looping phase status.
pub const ROBOT_FINAL_LOOP: i32 = 0x1e9;
/// Mega Man's Final Smash ending status.
pub const ROCKMAN_FINAL_END: i32 = 0x1ef;
/// Mega Man's Final Smash inhale status.
pub const ROCKMAN_FINAL_INHALE: i32 = 0x1eb;
/// Mega Man's Final Smash cinematic phase 1 status.
pub const ROCKMAN_FINAL_SCENE01: i32 = 0x1ec;
/// Mega Man's Final Smash cinematic phase 2 status.
pub const ROCKMAN_FINAL_SCENE02: i32 = 0x1ed;
/// Mega Man's Final Smash cinematic phase 5 status.
pub const ROCKMAN_FINAL_SCENE05: i32 = 0x1ee;
/// Roy's Final Smash attack phase status.
pub const ROY_FINAL_ATTACK: i32 = 0x1f1;
/// Roy's Final Smash dash phase status.
pub const ROY_FINAL_DASH: i32 = 0x1ef;
/// Roy's Final Smash dash ending status.
pub const ROY_FINAL_DASH_END: i32 = 0x1f0;
/// Roy's Final Smash ending status.
pub const ROY_FINAL_END: i32 = 0x1ee;
/// Shulk's Final Smash ending status.
pub const SHULK_FINAL_END: i32 = 0x1ec;
/// Shulk's Final Smash ready phase status.
pub const SHULK_FINAL_READY: i32 = 0x1e9;
/// Shulk's Final Smash scene attack phase status.
pub const SHULK_FINAL_SCENE_ATTACK: i32 = 0x1eb;
/// Shulk's Final Smash scene entry phase status.
pub const SHULK_FINAL_SCENE_ENTRY: i32 = 0x1ea;
/// Simon's Final Smash ending status.
pub const SIMON_FINAL_END: i32 = 0x1eb;
/// Simon's Final Smash ready phase status.
pub const SIMON_FINAL_READY: i32 = 0x1e7;
/// Simon's Final Smash cinematic phase 1 status.
pub const SIMON_FINAL_SCENE01: i32 = 0x1e8;
/// Simon's Final Smash cinematic phase 2 status.
pub const SIMON_FINAL_SCENE02: i32 = 0x1e9;
/// Simon's Final Smash cinematic phase 3 status.
pub const SIMON_FINAL_SCENE03: i32 = 0x1ea;
/// Snake's Final Smash appeal status.
pub const SNAKE_FINAL_APPEAL: i32 = 0x200;
/// Snake's Final Smash camera phase status.
pub const SNAKE_FINAL_CAMERA_ZOOM: i32 = 0x1fe;
/// Snake's Final Smash ending status.
pub const SNAKE_FINAL_END: i32 = 0x1ff;
/// Snake's Final Smash lock on status.
pub const SNAKE_FINAL_LOCK_ON: i32 = 0x1fd;
/// Sonic's Final Smash ending status.
pub const SONIC_FINAL_END: i32 = 0x1f2;
/// Zero Suit Samus's Final Smash ending status.
pub const SZEROSUIT_FINAL_END: i32 = 0x1eb;
/// Zero Suit Samus's Final Smash lock on status.
pub const SZEROSUIT_FINAL_LOCK_ON: i32 = 0x1ea;
/// Min Min's Final Smash ending status.
pub const TANTAN_FINAL_END: i32 = 0x1fe;
/// Min Min's Final Smash ready phase status.
pub const TANTAN_FINAL_READY: i32 = 0x1fa;
/// Min Min's Final Smash cinematic phase 1 status.
pub const TANTAN_FINAL_SCENE01: i32 = 0x1fb;
/// Min Min's Final Smash cinematic phase 2 status.
pub const TANTAN_FINAL_SCENE02: i32 = 0x1fc;
/// Min Min's Final Smash cinematic phase 3 status.
pub const TANTAN_FINAL_SCENE03: i32 = 0x1fd;
/// Sora's Final Smash ending status.
pub const TRAIL_FINAL_END: i32 = 0x1f4;
/// Sora's Final Smash ready phase status.
pub const TRAIL_FINAL_READY: i32 = 0x1ef;
/// Sora's Final Smash cinematic phase 1 status.
pub const TRAIL_FINAL_SCENE01: i32 = 0x1f0;
/// Sora's Final Smash cinematic phase 2 status.
pub const TRAIL_FINAL_SCENE02: i32 = 0x1f1;
/// Sora's Final Smash cinematic phase 3 status.
pub const TRAIL_FINAL_SCENE03: i32 = 0x1f2;
/// Sora's Final Smash cinematic phase 4 status.
pub const TRAIL_FINAL_SCENE04: i32 = 0x1f3;
/// Wario's Final Smash dash phase status.
pub const WARIO_FINAL_DASH: i32 = 0x1fb;
/// Wario's Final Smash dash ending status.
pub const WARIO_FINAL_DASH_END: i32 = 0x1fc;
/// Wario's Final Smash ending status.
pub const WARIO_FINAL_END: i32 = 0x1ff;
/// Wario's Final Smash ready phase status.
pub const WARIO_FINAL_READY: i32 = 0x1fd;
/// Wario's Final Smash scene status.
pub const WARIO_FINAL_SCENE: i32 = 0x1fe;
/// Wii Fit Trainer's Final Smash ending status.
pub const WIIFIT_FINAL_END: i32 = 0x1ee;
/// Wii Fit Trainer's Final Smash charge hold status.
pub const WIIFIT_FINAL_HOLD: i32 = 0x1ed;
/// Wolf's Final Smash control status.
pub const WOLF_FINAL_CONTROL: i32 = 0x1e8;
/// Wolf's Final Smash ending status.
pub const WOLF_FINAL_END: i32 = 0x1e9;
/// Wolf's Final Smash jump phase status.
pub const WOLF_FINAL_JUMP: i32 = 0x1e7;
/// Yoshi's Final Smash dash phase status.
pub const YOSHI_FINAL_DASH: i32 = 0x1ea;
/// Yoshi's Final Smash dash ending status.
pub const YOSHI_FINAL_DASH_END: i32 = 0x1eb;
/// Yoshi's Final Smash ending status.
pub const YOSHI_FINAL_END: i32 = 0x1ee;
/// Yoshi's Final Smash hit phase status.
pub const YOSHI_FINAL_HIT: i32 = 0x1ec;
/// Yoshi's Final Smash cinematic phase 1 status.
pub const YOSHI_FINAL_SCENE01: i32 = 0x1ed;
/// Zelda's Final Smash ending status.
pub const ZELDA_FINAL_END: i32 = 0x1ea;
/// Zelda's Final Smash finisher status.
pub const ZELDA_FINAL_FINISH: i32 = 0x1e9;
/// Zelda's Final Smash looping phase status.
pub const ZELDA_FINAL_LOOP: i32 = 0x1e8;
/// Zelda's Final Smash startup status.
pub const ZELDA_FINAL_START: i32 = 0x1e7;
/// Cloud's second Final Smash status.
pub const CLOUD_FINAL2: i32 = 0x1ef;
/// Cloud's second Final Smash attack phase status.
pub const CLOUD_FINAL2_ATTACK: i32 = 0x1f4;
/// Cloud's second Final Smash dash phase status.
pub const CLOUD_FINAL2_DASH: i32 = 0x1f0;
/// Cloud's second Final Smash dash ending status.
pub const CLOUD_FINAL2_DASH_END: i32 = 0x1f1;
/// Cloud's second Final Smash ending status.
pub const CLOUD_FINAL2_END: i32 = 0x1f6;
/// Cloud's second Final Smash fall phase status.
pub const CLOUD_FINAL2_FALL: i32 = 0x1f5;
/// Cloud's second Final Smash hit phase status.
pub const CLOUD_FINAL2_HIT: i32 = 0x1f2;
/// Cloud's second Final Smash movement phase status.
pub const CLOUD_FINAL2_MOVE: i32 = 0x1f3;
/// Cloud's Final Smash attack phase status.
pub const CLOUD_FINAL_ATTACK: i32 = 0x1ec;
/// Cloud's Final Smash dash phase status.
pub const CLOUD_FINAL_DASH: i32 = 0x1e8;
/// Cloud's Final Smash dash ending status.
pub const CLOUD_FINAL_DASH_END: i32 = 0x1e9;
/// Cloud's Final Smash ending status.
pub const CLOUD_FINAL_END: i32 = 0x1ee;
/// Cloud's Final Smash fall phase status.
pub const CLOUD_FINAL_FALL: i32 = 0x1ed;
/// Cloud's Final Smash hit phase status.
pub const CLOUD_FINAL_HIT: i32 = 0x1ea;
/// Cloud's Final Smash movement phase status.
pub const CLOUD_FINAL_MOVE: i32 = 0x1eb;
/// Diddy Kong's Final Smash charge phase status.
pub const DIDDY_FINAL_CHARGE: i32 = 0x1fb;
/// Diddy Kong's Final Smash ending status.
pub const DIDDY_FINAL_END: i32 = 0x1fe;
/// Diddy Kong's Final Smash finisher attack phase status.
pub const DIDDY_FINAL_FINISH_ATTACK: i32 = 0x1fc;
/// Diddy Kong's Final Smash flight phase status.
pub const DIDDY_FINAL_FLY: i32 = 0x1f9;
/// Diddy Kong's Final Smash ready phase charge phase status.
pub const DIDDY_FINAL_READY_CHARGE: i32 = 0x1fa;
/// Diddy Kong's Final Smash ready phase ending status.
pub const DIDDY_FINAL_READY_END: i32 = 0x1fd;
/// Diddy Kong's Final Smash startup status.
pub const DIDDY_FINAL_START: i32 = 0x1f7;
/// Diddy Kong's Final Smash wait phase flight phase status.
pub const DIDDY_FINAL_WAIT_FLY: i32 = 0x1f8;
/// Terry's Final Smash ending status.
pub const DOLLY_FINAL_END: i32 = 0x202;
/// Terry's Final Smash ready phase status.
pub const DOLLY_FINAL_READY: i32 = 0x1fc;
/// Terry's Final Smash cinematic phase 1 status.
pub const DOLLY_FINAL_SCENE01: i32 = 0x1fd;
/// Terry's Final Smash cinematic phase 2 status.
pub const DOLLY_FINAL_SCENE02: i32 = 0x1fe;
/// Terry's Final Smash cinematic phase 3 status.
pub const DOLLY_FINAL_SCENE03: i32 = 0x1ff;
/// Terry's Final Smash cinematic phase 4 status.
pub const DOLLY_FINAL_SCENE04: i32 = 0x200;
/// Terry's Final Smash cinematic phase 5 status.
pub const DOLLY_FINAL_SCENE05: i32 = 0x201;
/// Duck Hunt's Final Smash ending status.
pub const DUCKHUNT_FINAL_END: i32 = 0x1ea;
/// Duck Hunt's Final Smash ready phase status.
pub const DUCKHUNT_FINAL_READY: i32 = 0x1e4;
/// Duck Hunt's Final Smash cinematic phase 1 status.
pub const DUCKHUNT_FINAL_SCENE01: i32 = 0x1e5;
/// Duck Hunt's Final Smash cinematic phase 2 status.
pub const DUCKHUNT_FINAL_SCENE02: i32 = 0x1e6;
/// Duck Hunt's Final Smash cinematic phase 3 status.
pub const DUCKHUNT_FINAL_SCENE03: i32 = 0x1e7;
/// Duck Hunt's Final Smash cinematic phase 4 status.
pub const DUCKHUNT_FINAL_SCENE04: i32 = 0x1e8;
/// Duck Hunt's Final Smash cinematic phase 5 status.
pub const DUCKHUNT_FINAL_SCENE05: i32 = 0x1e9;
/// Mr. Game & Watch's Final Smash dash phase status.
pub const GAMEWATCH_FINAL_DASH: i32 = 0x1eb;
/// Mr. Game & Watch's Final Smash ending status.
pub const GAMEWATCH_FINAL_END: i32 = 0x204;
/// Mr. Game & Watch's Final Smash fall phase status.
pub const GAMEWATCH_FINAL_FALL: i32 = 0x1f4;
/// Mr. Game & Watch's Final Smash aerial fall status.
pub const GAMEWATCH_FINAL_FALL_AERIAL: i32 = 0x1f5;
/// Mr. Game & Watch's Final Smash jump phase status.
pub const GAMEWATCH_FINAL_JUMP: i32 = 0x1f2;
/// Mr. Game & Watch's Final Smash midair jump status.
pub const GAMEWATCH_FINAL_JUMP_AERIAL: i32 = 0x1f3;
/// Mr. Game & Watch's Final Smash jumpsquat status.
pub const GAMEWATCH_FINAL_JUMP_SQUAT: i32 = 0x1f1;
/// Mr. Game & Watch's Final Smash landing phase status.
pub const GAMEWATCH_FINAL_LANDING: i32 = 0x1f7;
/// Mr. Game & Watch's Final Smash landing phase light status.
pub const GAMEWATCH_FINAL_LANDING_LIGHT: i32 = 0x1f8;
/// Mr. Game & Watch's Final Smash platform pass-through status.
pub const GAMEWATCH_FINAL_PASS: i32 = 0x1f6;
/// Mr. Game & Watch's Final Smash run phase status.
pub const GAMEWATCH_FINAL_RUN: i32 = 0x1ec;
/// Mr. Game & Watch's Final Smash run phase brake status.
pub const GAMEWATCH_FINAL_RUN_BRAKE: i32 = 0x1ed;
/// Mr. Game & Watch's Final Smash swim dash phase status.
pub const GAMEWATCH_FINAL_SWIM_DASH: i32 = 0x1fd;
/// Mr. Game & Watch's Final Smash swim dive status.
pub const GAMEWATCH_FINAL_SWIM_DIVE: i32 = 0x1f9;
/// Mr. Game & Watch's Final Smash swim jumpsquat status.
pub const GAMEWATCH_FINAL_SWIM_JUMP_SQUAT: i32 = 0x203;
/// Mr. Game & Watch's Final Smash swim rising phase status.
pub const GAMEWATCH_FINAL_SWIM_RISE: i32 = 0x1fa;
/// Mr. Game & Watch's Final Smash swim run phase status.
pub const GAMEWATCH_FINAL_SWIM_RUN: i32 = 0x1fe;
/// Mr. Game & Watch's Final Smash swim braking status.
pub const GAMEWATCH_FINAL_SWIM_RUN_BRAKE: i32 = 0x1ff;
/// Mr. Game & Watch's Final Smash swim turnaround phase status.
pub const GAMEWATCH_FINAL_SWIM_TURN: i32 = 0x200;
/// Mr. Game & Watch's Final Smash swim turn-dash status.
pub const GAMEWATCH_FINAL_SWIM_TURN_DASH: i32 = 0x201;
/// Mr. Game & Watch's Final Smash swim turn-run status.
pub const GAMEWATCH_FINAL_SWIM_TURN_RUN: i32 = 0x202;
/// Mr. Game & Watch's Final Smash swim wait phase status.
pub const GAMEWATCH_FINAL_SWIM_WAIT: i32 = 0x1fb;
/// Mr. Game & Watch's Final Smash swim walk phase status.
pub const GAMEWATCH_FINAL_SWIM_WALK: i32 = 0x1fc;
/// Mr. Game & Watch's Final Smash turnaround phase status.
pub const GAMEWATCH_FINAL_TURN: i32 = 0x1ee;
/// Mr. Game & Watch's Final Smash turn-dash phase status.
pub const GAMEWATCH_FINAL_TURN_DASH: i32 = 0x1ef;
/// Mr. Game & Watch's Final Smash turn-run phase status.
pub const GAMEWATCH_FINAL_TURN_RUN: i32 = 0x1f0;
/// Mr. Game & Watch's Final Smash wait phase status.
pub const GAMEWATCH_FINAL_WAIT: i32 = 0x1e9;
/// Mr. Game & Watch's Final Smash walk phase status.
pub const GAMEWATCH_FINAL_WALK: i32 = 0x1ea;
/// Incineroar's Final Smash dash phase status.
pub const GAOGAEN_FINAL_DASH: i32 = 0x1ed;
/// Incineroar's Final Smash dash ending status.
pub const GAOGAEN_FINAL_DASH_END: i32 = 0x1ee;
/// Incineroar's Final Smash ending status.
pub const GAOGAEN_FINAL_END: i32 = 0x1f3;
/// Incineroar's Final Smash ready phase status.
pub const GAOGAEN_FINAL_READY: i32 = 0x1ef;
/// Incineroar's Final Smash cinematic phase 1 status.
pub const GAOGAEN_FINAL_SCENE01: i32 = 0x1f0;
/// Incineroar's Final Smash cinematic phase 2 status.
pub const GAOGAEN_FINAL_SCENE02: i32 = 0x1f1;
/// Incineroar's Final Smash cinematic phase 3 status.
pub const GAOGAEN_FINAL_SCENE03: i32 = 0x1f2;
/// King K. Rool's Final Smash dash phase status.
pub const KROOL_FINAL_DASH: i32 = 0x1f1;
/// King K. Rool's Final Smash dash ending status.
pub const KROOL_FINAL_DASH_END: i32 = 0x1f2;
/// King K. Rool's Final Smash ending status.
pub const KROOL_FINAL_END: i32 = 0x1f8;
/// King K. Rool's Final Smash ready phase status.
pub const KROOL_FINAL_READY: i32 = 0x1f3;
/// King K. Rool's Final Smash cinematic phase 1 status.
pub const KROOL_FINAL_SCENE01: i32 = 0x1f4;
/// King K. Rool's Final Smash cinematic phase 2 status.
pub const KROOL_FINAL_SCENE02: i32 = 0x1f5;
/// King K. Rool's Final Smash cinematic phase 3 status.
pub const KROOL_FINAL_SCENE03: i32 = 0x1f6;
/// King K. Rool's Final Smash cinematic phase 4 status.
pub const KROOL_FINAL_SCENE04: i32 = 0x1f7;
/// Pikachu's Final Smash attack phase status.
pub const PIKACHU_FINAL_ATTACK: i32 = 0x1eb;
/// Pikachu's Final Smash second attack status.
pub const PIKACHU_FINAL_ATTACK_2: i32 = 0x1ec;
/// Pikachu's Final Smash finishing attack status.
pub const PIKACHU_FINAL_ATTACK_FINISH: i32 = 0x1ed;
/// Pikachu's Final Smash dash phase status.
pub const PIKACHU_FINAL_DASH: i32 = 0x1e8;
/// Pikachu's Final Smash dash ending status.
pub const PIKACHU_FINAL_DASH_END: i32 = 0x1e9;
/// Pikachu's Final Smash ending status.
pub const PIKACHU_FINAL_END: i32 = 0x1ef;
/// Pikachu's Final Smash hit phase status.
pub const PIKACHU_FINAL_HIT: i32 = 0x1ea;
/// Pikachu's Final Smash return phase status.
pub const PIKACHU_FINAL_RETURN: i32 = 0x1ee;
/// Robin's Final Smash attack phase status.
pub const REFLET_FINAL_ATTACK: i32 = 0x1fc;
/// Robin's Final Smash chrom attack phase status.
pub const REFLET_FINAL_CHROM_ATTACK: i32 = 0x1f6;
/// Robin's Final Smash chrom dash phase status.
pub const REFLET_FINAL_CHROM_DASH: i32 = 0x1f1;
/// Robin's Final Smash chrom entry phase status.
pub const REFLET_FINAL_CHROM_ENTRY: i32 = 0x1f0;
/// Robin's Final Smash chrom exit phase status.
pub const REFLET_FINAL_CHROM_EXIT: i32 = 0x1f7;
/// Robin's Final Smash chrom launch phase status.
pub const REFLET_FINAL_CHROM_LAUNCH: i32 = 0x1f2;
/// Robin's Final Smash chrom miss phase status.
pub const REFLET_FINAL_CHROM_MISS: i32 = 0x1f3;
/// Robin's Final Smash chrom ready phase status.
pub const REFLET_FINAL_CHROM_READY: i32 = 0x1f5;
/// Robin's Final Smash chrom rush phase status.
pub const REFLET_FINAL_CHROM_RUSH: i32 = 0x1f4;
/// Robin's Final Smash ending status.
pub const REFLET_FINAL_END: i32 = 0x1ef;
/// Robin's Final Smash failed phase status.
pub const REFLET_FINAL_FAIL: i32 = 0x1ed;
/// Robin's Final Smash hit phase status.
pub const REFLET_FINAL_HIT: i32 = 0x1fa;
/// Robin's Final Smash movement phase status.
pub const REFLET_FINAL_MOVE: i32 = 0x1fb;
/// Robin's Final Smash ready phase status.
pub const REFLET_FINAL_READY: i32 = 0x1ee;
/// Robin's Final Smash startup status.
pub const REFLET_FINAL_START: i32 = 0x1ec;
/// Ridley's Final Smash dash phase status.
pub const RIDLEY_FINAL_DASH: i32 = 0x1f9;
/// Ridley's Final Smash dash ending status.
pub const RIDLEY_FINAL_DASH_END: i32 = 0x1fa;
/// Ridley's Final Smash ending status.
pub const RIDLEY_FINAL_END: i32 = 0x201;
/// Ridley's Final Smash ready phase status.
pub const RIDLEY_FINAL_READY: i32 = 0x1fb;
/// Ridley's Final Smash cinematic phase 1 status.
pub const RIDLEY_FINAL_SCENE01: i32 = 0x1fc;
/// Ridley's Final Smash cinematic phase 2 status.
pub const RIDLEY_FINAL_SCENE02: i32 = 0x1fd;
/// Ridley's Final Smash cinematic phase 3 status.
pub const RIDLEY_FINAL_SCENE03: i32 = 0x1fe;
/// Ridley's Final Smash cinematic phase 4 status.
pub const RIDLEY_FINAL_SCENE04: i32 = 0x1ff;
/// Ridley's Final Smash cinematic phase 5 status.
pub const RIDLEY_FINAL_SCENE05: i32 = 0x200;
/// Ryu's second Final Smash status.
pub const RYU_FINAL2: i32 = 0x1fe;
/// Ryu's second Final Smash aerial ending status.
pub const RYU_FINAL2_AIR_END: i32 = 0x201;
/// Ryu's second Final Smash fall phase status.
pub const RYU_FINAL2_FALL: i32 = 0x1ff;
/// Ryu's second Final Smash landing phase status.
pub const RYU_FINAL2_LANDING: i32 = 0x200;
/// Ryu's Final Smash aerial ending status.
pub const RYU_FINAL_AIR_END: i32 = 0x1fc;
/// Ryu's Final Smash fall phase status.
pub const RYU_FINAL_FALL: i32 = 0x1fa;
/// Ryu's Final Smash hit phase status.
pub const RYU_FINAL_HIT: i32 = 0x1fd;
/// Ryu's Final Smash jump phase status.
pub const RYU_FINAL_JUMP: i32 = 0x1f9;
/// Ryu's Final Smash landing phase status.
pub const RYU_FINAL_LANDING: i32 = 0x1fb;
/// Samus's Final Smash ending airborne status.
pub const SAMUS_FINAL_END_A: i32 = 0x1f5;
/// Samus's Final Smash ending grounded status.
pub const SAMUS_FINAL_END_G: i32 = 0x1f4;
/// Samus's Final Smash looping phase airborne status.
pub const SAMUS_FINAL_LOOP_A: i32 = 0x1f3;
/// Samus's Final Smash looping phase grounded status.
pub const SAMUS_FINAL_LOOP_G: i32 = 0x1f2;
/// Samus's Final Smash startup airborne status.
pub const SAMUS_FINAL_START_A: i32 = 0x1f1;
/// Samus's Final Smash startup grounded status.
pub const SAMUS_FINAL_START_G: i32 = 0x1f0;
/// Samus's Final Smash transformation into Zero Suit Samus status.
pub const SAMUS_FINAL_SZEROSUIT: i32 = 0x1ef;
/// Sheik's Final Smash attack phase status.
pub const SHEIK_FINAL_ATTACK: i32 = 0x1f0;
/// Sheik's Final Smash dash phase status.
pub const SHEIK_FINAL_DASH: i32 = 0x1ed;
/// Sheik's Final Smash dash ending status.
pub const SHEIK_FINAL_DASH_END: i32 = 0x1ee;
/// Sheik's Final Smash ending status.
pub const SHEIK_FINAL_END: i32 = 0x1f2;
/// Sheik's Final Smash finisher status.
pub const SHEIK_FINAL_FINISH: i32 = 0x1f1;
/// Sheik's Final Smash hit phase status.
pub const SHEIK_FINAL_HIT: i32 = 0x1ef;
/// Sheik's Final Smash startup status.
pub const SHEIK_FINAL_START: i32 = 0x1ec;
