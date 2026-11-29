// Public factual ID tables: ultimate-research/skyline-smash d2ca90d9ecffdf9bf58efe6bcf4dd49f62ea1435 src/lua_const.rs.
// Display names matched by internal name (NOT roster-array order) from rubendal/ssbu src/assets/character{GameNames,Names}.json.
import { describeMotionIdentifier } from './motion-labels.mjs';
import fighterStatusReference from './fighter-statuses.json' with { type: 'json' };
import { fighterAssetForKind } from './local-assets.mjs';

const fighterNames = {
  "0": "Mario",
  "1": "Donkey Kong",
  "2": "Link",
  "3": "Samus",
  "4": "Dark Samus",
  "5": "Yoshi",
  "6": "Kirby",
  "7": "Fox",
  "8": "Pikachu",
  "9": "Luigi",
  "10": "Ness",
  "11": "Captain Falcon",
  "12": "Jigglypuff",
  "13": "Peach",
  "14": "Daisy",
  "15": "Bowser",
  "16": "Sheik",
  "17": "Zelda",
  "18": "Dr. Mario",
  "19": "Pichu",
  "20": "Falco",
  "21": "Marth",
  "22": "Lucina",
  "23": "Young Link",
  "24": "Ganondorf",
  "25": "Mewtwo",
  "26": "Roy",
  "27": "Chrom",
  "28": "Mr Game And Watch",
  "29": "Meta Knight",
  "30": "Pit",
  "31": "Dark Pit",
  "32": "Zero Suit Samus",
  "33": "Wario",
  "34": "Snake",
  "35": "Ike",
  "36": "Squirtle",
  "37": "Ivysaur",
  "38": "Charizard",
  "39": "Diddy Kong",
  "40": "Lucas",
  "41": "Sonic",
  "42": "King Dedede",
  "43": "Olimar",
  "44": "Lucario",
  "45": "R.O.B",
  "46": "Toon Link",
  "47": "Wolf",
  "48": "Villager",
  "49": "Mega Man",
  "50": "Wii Fit Trainer",
  "51": "Rosalina And Luma",
  "52": "Little Mac",
  "53": "Greninja",
  "54": "Palutena",
  "55": "PAC-MAN",
  "56": "Robin",
  "57": "Shulk",
  "58": "Bowser Jr",
  "59": "Duck Hunt",
  "60": "Ryu",
  "61": "Ken",
  "62": "Cloud",
  "63": "Corrin",
  "64": "Bayonetta",
  "65": "Inkling",
  "66": "Ridley",
  "67": "Simon",
  "68": "Richter",
  "69": "King K. Rool",
  "70": "Isabelle",
  "71": "Incineroar",
  "72": "Mii Brawler",
  "73": "Mii Swordfighter",
  "74": "Mii Gunner",
  "75": "Ice Climbers",
  "76": "Ice Climbers (Nana)",
  "77": "BASE NUM / KOOPAG / OTHER HEAD",
  "78": "MIIENEMYF",
  "79": "MIIENEMYS",
  "80": "MIIENEMYG / OTHER TAIL",
  "81": "Piranha Plant",
  "82": "Joker",
  "83": "Hero",
  "84": "Banjo & Kazooie",
  "85": "Terry",
  "86": "Byleth",
  "87": "Min Min",
  "88": "Steve",
  "89": "Sephiroth",
  "90": "Pyra",
  "91": "Mythra",
  "92": "Kazuya",
  "93": "Sora",
  "94": "ALL",
  "109": "TABLE EX START",
  "110": "ICE CLIMBER",
  "111": "ZENIGAME",
  "112": "FUSHIGISOU",
  "113": "LIZARDON",
  "114": "PTRAINER",
  "115": "FLAME",
  "116": "LIGHT",
  "117": "ELEMENT",
  "118": "TABLE EX TERM",
  "119": "RANDOM"
};
const statusNames = {
  "0": [
    "WAIT"
  ],
  "1": [
    "WALK"
  ],
  "2": [
    "WALK_BRAKE"
  ],
  "3": [
    "DASH"
  ],
  "4": [
    "RUN"
  ],
  "5": [
    "RUN_BRAKE"
  ],
  "6": [
    "TURN"
  ],
  "7": [
    "TURN_DASH"
  ],
  "8": [
    "TURN_RUN"
  ],
  "9": [
    "TURN_RUN_BRAKE"
  ],
  "10": [
    "JUMP_SQUAT"
  ],
  "11": [
    "JUMP"
  ],
  "12": [
    "JUMP_AERIAL"
  ],
  "13": [
    "FLY"
  ],
  "14": [
    "FALL"
  ],
  "15": [
    "FALL_AERIAL"
  ],
  "16": [
    "FALL_SPECIAL"
  ],
  "17": [
    "SQUAT"
  ],
  "18": [
    "SQUAT_WAIT"
  ],
  "19": [
    "SQUAT_F"
  ],
  "20": [
    "SQUAT_B"
  ],
  "21": [
    "SQUAT_RV"
  ],
  "22": [
    "LANDING"
  ],
  "23": [
    "LANDING_LIGHT"
  ],
  "24": [
    "LANDING_ATTACK_AIR"
  ],
  "25": [
    "LANDING_FALL_SPECIAL"
  ],
  "26": [
    "LANDING_DAMAGE_LIGHT"
  ],
  "27": [
    "GUARD_ON"
  ],
  "28": [
    "GUARD"
  ],
  "29": [
    "GUARD_OFF"
  ],
  "30": [
    "GUARD_DAMAGE"
  ],
  "31": [
    "ESCAPE"
  ],
  "32": [
    "ESCAPE_F"
  ],
  "33": [
    "ESCAPE_B"
  ],
  "34": [
    "ESCAPE_AIR"
  ],
  "35": [
    "ESCAPE_AIR_SLIDE"
  ],
  "36": [
    "REBOUND_STOP"
  ],
  "37": [
    "REBOUND"
  ],
  "38": [
    "REBOUND_JUMP"
  ],
  "39": [
    "ATTACK"
  ],
  "40": [
    "ATTACK_100"
  ],
  "41": [
    "ATTACK_DASH"
  ],
  "42": [
    "ATTACK_S3"
  ],
  "43": [
    "ATTACK_HI3"
  ],
  "44": [
    "ATTACK_LW3"
  ],
  "45": [
    "ATTACK_S4_START"
  ],
  "46": [
    "ATTACK_S4_HOLD"
  ],
  "47": [
    "ATTACK_S4"
  ],
  "48": [
    "ATTACK_LW4_START"
  ],
  "49": [
    "ATTACK_LW4_HOLD"
  ],
  "50": [
    "ATTACK_LW4"
  ],
  "51": [
    "ATTACK_HI4_START"
  ],
  "52": [
    "ATTACK_HI4_HOLD"
  ],
  "53": [
    "ATTACK_HI4"
  ],
  "54": [
    "ATTACK_AIR"
  ],
  "55": [
    "CATCH"
  ],
  "56": [
    "CATCH_PULL"
  ],
  "57": [
    "CATCH_DASH"
  ],
  "58": [
    "CATCH_DASH_PULL"
  ],
  "59": [
    "CATCH_TURN"
  ],
  "60": [
    "CATCH_WAIT"
  ],
  "61": [
    "CATCH_ATTACK"
  ],
  "62": [
    "CATCH_CUT"
  ],
  "63": [
    "CATCH_JUMP"
  ],
  "64": [
    "THROW"
  ],
  "65": [
    "CAPTURE_PULLED"
  ],
  "66": [
    "CAPTURE_WAIT"
  ],
  "67": [
    "CAPTURE_DAMAGE"
  ],
  "68": [
    "CAPTURE_CUT"
  ],
  "69": [
    "CAPTURE_JUMP"
  ],
  "70": [
    "THROWN"
  ],
  "71": [
    "DAMAGE"
  ],
  "72": [
    "DAMAGE_AIR"
  ],
  "73": [
    "DAMAGE_FLY"
  ],
  "74": [
    "DAMAGE_FLY_ROLL"
  ],
  "75": [
    "DAMAGE_FLY_METEOR"
  ],
  "76": [
    "DAMAGE_FLY_REFLECT_LR"
  ],
  "77": [
    "DAMAGE_FLY_REFLECT_U"
  ],
  "78": [
    "DAMAGE_FLY_REFLECT_D"
  ],
  "79": [
    "DAMAGE_FALL"
  ],
  "80": [
    "DOWN"
  ],
  "81": [
    "DOWN_SPOT"
  ],
  "82": [
    "DOWN_CONTINUE"
  ],
  "83": [
    "DOWN_WAIT"
  ],
  "84": [
    "DOWN_WAIT_CONTINUE"
  ],
  "85": [
    "DOWN_EAT"
  ],
  "86": [
    "LAY_DOWN"
  ],
  "87": [
    "DOWN_STAND"
  ],
  "88": [
    "DOWN_STAND_FB"
  ],
  "89": [
    "DOWN_STAND_ATTACK"
  ],
  "90": [
    "DOWN_DAMAGE"
  ],
  "91": [
    "DOWN_REFLECT_LR"
  ],
  "92": [
    "SHIELD_BREAK_FLY"
  ],
  "93": [
    "SHIELD_BREAK_FALL"
  ],
  "94": [
    "SHIELD_BREAK_DOWN"
  ],
  "95": [
    "FURAFURA_STAND"
  ],
  "96": [
    "FURAFURA"
  ],
  "97": [
    "FURAFURA_END"
  ],
  "98": [
    "DAMAGE_SONG_START"
  ],
  "99": [
    "DAMAGE_SONG"
  ],
  "100": [
    "DAMAGE_SONG_FALL"
  ],
  "101": [
    "DAMAGE_SONG_END"
  ],
  "102": [
    "BIND"
  ],
  "103": [
    "PASSIVE"
  ],
  "104": [
    "PASSIVE_FB"
  ],
  "105": [
    "PASSIVE_WALL"
  ],
  "106": [
    "PASSIVE_WALL_JUMP"
  ],
  "107": [
    "PASSIVE_CEIL"
  ],
  "108": [
    "STOP_WALL"
  ],
  "109": [
    "STOP_CEIL"
  ],
  "110": [
    "WALL_JUMP"
  ],
  "111": [
    "ATTACH_WALL"
  ],
  "112": [
    "ATTACH_WALL_WAIT"
  ],
  "113": [
    "DETACH_WALL"
  ],
  "114": [
    "DETACH_WALL_FALL"
  ],
  "115": [
    "DETACH_WALL_JUMP"
  ],
  "116": [
    "PASS"
  ],
  "117": [
    "CLIFF_CATCH_MOVE"
  ],
  "118": [
    "CLIFF_CATCH"
  ],
  "119": [
    "CLIFF_WAIT"
  ],
  "120": [
    "CLIFF_ATTACK"
  ],
  "121": [
    "CLIFF_CLIMB"
  ],
  "122": [
    "CLIFF_ESCAPE"
  ],
  "123": [
    "CLIFF_JUMP1"
  ],
  "124": [
    "CLIFF_JUMP2"
  ],
  "125": [
    "CLIFF_JUMP3"
  ],
  "126": [
    "OTTOTTO"
  ],
  "127": [
    "OTTOTTO_WAIT"
  ],
  "128": [
    "MISS_FOOT"
  ],
  "129": [
    "GLIDE_START"
  ],
  "130": [
    "GLIDE"
  ],
  "131": [
    "GLIDE_LANDING"
  ],
  "132": [
    "GLIDE_ATTACK"
  ],
  "133": [
    "GLIDE_END"
  ],
  "134": [
    "SLIP"
  ],
  "135": [
    "SLIP_DAMAGE"
  ],
  "136": [
    "SLIP_WAIT"
  ],
  "137": [
    "SLIP_STAND"
  ],
  "138": [
    "SLIP_STAND_ATTACK"
  ],
  "139": [
    "SLIP_STAND_F"
  ],
  "140": [
    "SLIP_STAND_B"
  ],
  "141": [
    "ITEM_LIGHT_PICKUP"
  ],
  "142": [
    "ITEM_HEAVY_PICKUP"
  ],
  "143": [
    "ITEM_THROW"
  ],
  "144": [
    "ITEM_THROW_DASH"
  ],
  "145": [
    "ITEM_LIFT_WAIT"
  ],
  "146": [
    "ITEM_LIFT_TURN"
  ],
  "147": [
    "ITEM_LIFT_WALK"
  ],
  "148": [
    "ITEM_THROW_HEAVY"
  ],
  "149": [
    "ITEM_SWING"
  ],
  "150": [
    "ITEM_SWING_S3"
  ],
  "151": [
    "ITEM_SWING_S4_START"
  ],
  "152": [
    "ITEM_SWING_S4"
  ],
  "153": [
    "ITEM_SWING_S4_HOLD"
  ],
  "154": [
    "ITEM_SWING_DASH"
  ],
  "155": [
    "ITEM_SHOOT_WAIT"
  ],
  "156": [
    "ITEM_SHOOT_WALK_F"
  ],
  "157": [
    "ITEM_SHOOT_WALK_BRAKE_F"
  ],
  "158": [
    "ITEM_SHOOT_WALK_B"
  ],
  "159": [
    "ITEM_SHOOT_WALK_BRAKE_B"
  ],
  "160": [
    "ITEM_SHOOT_TURN"
  ],
  "161": [
    "ITEM_SHOOT_JUMP_SQUAT"
  ],
  "162": [
    "ITEM_SHOOT_JUMP"
  ],
  "163": [
    "ITEM_SHOOT_JUMP_AERIAL"
  ],
  "164": [
    "ITEM_SHOOT_FLY"
  ],
  "165": [
    "ITEM_SHOOT_AIR"
  ],
  "166": [
    "ITEM_SHOOT_LANDING"
  ],
  "167": [
    "ITEM_SCREW_JUMP"
  ],
  "168": [
    "ITEM_SCREW_JUMP_AERIAL"
  ],
  "169": [
    "ITEM_SCREW_FALL"
  ],
  "170": [
    "ITEM_ASSIST_HOIST"
  ],
  "171": [
    "SWIM_DIVE"
  ],
  "172": [
    "SWIM_RISE"
  ],
  "173": [
    "SWIM_UP"
  ],
  "174": [
    "SWIM_WAIT"
  ],
  "175": [
    "SWIM"
  ],
  "176": [
    "SWIM_END"
  ],
  "177": [
    "SWIM_TURN"
  ],
  "178": [
    "SWIM_JUMP"
  ],
  "179": [
    "SWIM_DROWN"
  ],
  "180": [
    "SWIM_DROWN_OUT"
  ],
  "181": [
    "DEAD"
  ],
  "182": [
    "REBIRTH"
  ],
  "183": [
    "PLATE_WAIT"
  ],
  "184": [
    "TREAD_JUMP"
  ],
  "185": [
    "TREAD_DAMAGE"
  ],
  "186": [
    "TREAD_DAMAGE_RV"
  ],
  "187": [
    "TREAD_DAMAGE_AIR"
  ],
  "188": [
    "TREAD_FALL"
  ],
  "189": [
    "CLUNG_GANON"
  ],
  "190": [
    "CATCHED_GANON"
  ],
  "191": [
    "CATCHED_AIR_GANON"
  ],
  "192": [
    "CATCHED_AIR_FALL_GANON"
  ],
  "193": [
    "CATCHED_AIR_END_GANON"
  ],
  "194": [
    "CATCHED_CUT_GANON"
  ],
  "195": [
    "CLUNG_CAPTAIN"
  ],
  "196": [
    "KOOPA_DIVED"
  ],
  "197": [
    "SHOULDERED_DONKEY_START"
  ],
  "198": [
    "SHOULDERED_DONKEY"
  ],
  "199": [
    "SHOULDERED_DONKEY_THROWN"
  ],
  "200": [
    "BURY"
  ],
  "201": [
    "BURY_WAIT"
  ],
  "202": [
    "BURY_JUMP"
  ],
  "203": [
    "ICE"
  ],
  "204": [
    "ICE_JUMP"
  ],
  "205": [
    "GIMMICK_DOOR"
  ],
  "206": [
    "GIMMICK_BARREL"
  ],
  "207": [
    "GIMMICK_SPRING"
  ],
  "208": [
    "GIMMICK_SPRING_JUMP"
  ],
  "209": [
    "GIMMICK_SPRING_BACK"
  ],
  "210": [
    "GIMMICK_PIPE"
  ],
  "211": [
    "GIMMICK_TORNADO"
  ],
  "212": [
    "GIMMICK_FISH_CAPTURE"
  ],
  "213": [
    "GIMMICK_DRUM"
  ],
  "214": [
    "WARPSTAR"
  ],
  "215": [
    "WARPSTAR_JUMP"
  ],
  "216": [
    "DRAGOON_RIDE"
  ],
  "217": [
    "HAMMER_WAIT"
  ],
  "218": [
    "HAMMER_WALK"
  ],
  "219": [
    "HAMMER_TURN"
  ],
  "220": [
    "HAMMER_JUMP_SQUAT"
  ],
  "221": [
    "HAMMER_JUMP"
  ],
  "222": [
    "HAMMER_FALL"
  ],
  "223": [
    "HAMMER_LANDING"
  ],
  "224": [
    "LINK_FINAL"
  ],
  "225": [
    "LINK_FINAL_ARROW_HIT"
  ],
  "226": [
    "PIT_FALL"
  ],
  "227": [
    "THROW_KIRBY"
  ],
  "228": [
    "BIG"
  ],
  "229": [
    "SMALL"
  ],
  "230": [
    "SWALLOWED"
  ],
  "231": [
    "SWALLOWED_CANCEL"
  ],
  "232": [
    "SWALLOWED_CANCELED"
  ],
  "233": [
    "SWALLOWED_CAPTURE"
  ],
  "234": [
    "SWALLOWED_DRINK"
  ],
  "235": [
    "SWALLOWED_THROWN"
  ],
  "236": [
    "SWALLOWED_THROWN_STAR"
  ],
  "237": [
    "BITTEN_WARIO_START"
  ],
  "238": [
    "BITTEN_WARIO"
  ],
  "239": [
    "BITTEN_WARIO_END"
  ],
  "240": [
    "CLUNG_DIDDY"
  ],
  "241": [
    "CLUNG_DAMAGE_DIDDY"
  ],
  "242": [
    "CLUNG_THROWN_DIDDY"
  ],
  "243": [
    "CAPTURE_YOSHI"
  ],
  "244": [
    "YOSHI_EGG"
  ],
  "245": [
    "CAPTURE_PULLED_YOSHI"
  ],
  "246": [
    "CAPTURE_WAIT_YOSHI"
  ],
  "247": [
    "CAPTURE_DAMAGE_YOSHI"
  ],
  "248": [
    "AIR_LASSO"
  ],
  "249": [
    "AIR_LASSO_REACH"
  ],
  "250": [
    "AIR_LASSO_HANG"
  ],
  "251": [
    "AIR_LASSO_REWIND"
  ],
  "252": [
    "AIR_LASSO_FAILURE"
  ],
  "253": [
    "AIR_LASSO_LANDING"
  ],
  "254": [
    "CATCHED_REFLET"
  ],
  "255": [
    "CAPTURE_MASTERHAND"
  ],
  "256": [
    "KILLER"
  ],
  "257": [
    "ITEM_GRASS_PULL"
  ],
  "258": [
    "GIMMICK_EATEN"
  ],
  "259": [
    "GENESIS_SHOOT_START"
  ],
  "260": [
    "GENESIS_SHOOT"
  ],
  "261": [
    "GENESIS_SHOOT_END"
  ],
  "262": [
    "GENESIS_GET"
  ],
  "263": [
    "DEMO"
  ],
  "264": [
    "CAPTURE_ITEM"
  ],
  "265": [
    "CAPTURE_BEETLE"
  ],
  "266": [
    "CAPTURE_BLACKHOLE"
  ],
  "267": [
    "CAPTURE_BEITCRANE"
  ],
  "268": [
    "CAPTURE_KAWASAKI"
  ],
  "269": [
    "CAPTURE_DRIVER"
  ],
  "270": [
    "CAPTURE_MIMIKKYU"
  ],
  "271": [
    "CAPTURE_CLAPTRAP"
  ],
  "272": [
    "KASEY_WARP"
  ],
  "273": [
    "LADDER_CATCH"
  ],
  "274": [
    "LADDER_CATCH_BOTTOM"
  ],
  "275": [
    "LADDER"
  ],
  "276": [
    "LADDER_ATTACK"
  ],
  "277": [
    "LADDER_END"
  ],
  "278": [
    "CLIFF_ROBBED"
  ],
  "279": [
    "METAKNIGHT_FINAL_DAMAGE_FLY"
  ],
  "280": [
    "METAKNIGHT_FINAL_DAMAGE"
  ],
  "281": [
    "METAKNIGHT_FINAL_DAMAGE_FALL"
  ],
  "282": [
    "ITEM_ROCKETBELT_HOVER"
  ],
  "283": [
    "ITEM_ROCKETBELT_HOVER_KEEP"
  ],
  "284": [
    "ITEM_ROCKETBELT_HOP"
  ],
  "285": [
    "ITEM_SPECIALFLAG_HOIST"
  ],
  "286": [
    "KILLER_JUMP"
  ],
  "287": [
    "FINAL_VISUAL_ATTACK_OTHER"
  ],
  "288": [
    "CAPTAIN_FINAL_START"
  ],
  "289": [
    "CAPTAIN_FINAL_FURAFURA"
  ],
  "290": [
    "CAPTAIN_FINAL_CLASH"
  ],
  "291": [
    "CAPTAIN_FINAL_END"
  ],
  "292": [
    "CAPTURE_BOSSGALAGA"
  ],
  "293": [
    "ROCKMAN_FINAL_TARGET_SCENE01"
  ],
  "294": [
    "ROCKMAN_FINAL_TARGET_SCENE02"
  ],
  "295": [
    "ROCKMAN_FINAL_TARGET_END"
  ],
  "296": [
    "DUCKHUNT_FINAL_START"
  ],
  "297": [
    "DUCKHUNT_FINAL_FURAFURA"
  ],
  "298": [
    "DUCKHUNT_FINAL_END"
  ],
  "299": [
    "PACMAN_FINAL_EATEN"
  ],
  "300": [
    "SHULK_FINAL_START"
  ],
  "301": [
    "SHULK_FINAL_FURAFURA"
  ],
  "302": [
    "SHULK_FINAL_END"
  ],
  "303": [
    "MURABITO_FINAL_CAPTURE"
  ],
  "304": [
    "PALUTENA_FINAL_BLACKHOLE"
  ],
  "305": [
    "KIRBY_FINAL_CAPTURE"
  ],
  "306": [
    "LITTLEMAC_KO_CAPTURE"
  ],
  "307": [
    "CAPTURE_NABBIT"
  ],
  "308": [
    "CAPTURE_MASTERCORE"
  ],
  "309": [
    "LUIGI_FINAL_VACUUM"
  ],
  "310": [
    "LUIGI_FINAL_SHOOT"
  ],
  "311": [
    "IKE_FINAL_DAMAGE_FLY"
  ],
  "312": [
    "IKE_FINAL_DAMAGE"
  ],
  "313": [
    "IKE_FINAL_DAMAGE_FALL"
  ],
  "314": [
    "ZOROARK_FINAL_DAMAGE_FLY"
  ],
  "315": [
    "ZOROARK_FINAL_DAMAGE"
  ],
  "316": [
    "ZOROARK_FINAL_DAMAGE_FALL"
  ],
  "317": [
    "MIIFIGHTER_FINAL_DAMAGE_FLY"
  ],
  "318": [
    "MIIFIGHTER_FINAL_DAMAGE"
  ],
  "319": [
    "MIIFIGHTER_FINAL_DAMAGE_FALL"
  ],
  "320": [
    "GEKKOUGA_FINAL_DAMAGE_FLY"
  ],
  "321": [
    "GEKKOUGA_FINAL_DAMAGE"
  ],
  "322": [
    "GEKKOUGA_FINAL_DAMAGE_FALL"
  ],
  "323": [
    "REFLET_FINAL_DAMAGE_FLY"
  ],
  "324": [
    "REFLET_FINAL_DAMAGE"
  ],
  "325": [
    "REFLET_FINAL_DAMAGE_FALL"
  ],
  "326": [
    "MEWTWO_THROWN"
  ],
  "327": [
    "PSYCHOBREAK"
  ],
  "328": [
    "SAVING_DAMAGE"
  ],
  "329": [
    "SAVING_DAMAGE_FLY"
  ],
  "330": [
    "RYU_FINAL_DAMAGE"
  ],
  "331": [
    "RYU_FINAL_DAMAGE_FLY"
  ],
  "332": [
    "SAVING_DAMAGE_AIR"
  ],
  "333": [
    "CLOUD_FINAL_DAMAGE_FLY"
  ],
  "334": [
    "CLOUD_FINAL_DAMAGE"
  ],
  "335": [
    "CLOUD_FINAL_DAMAGE_FALL"
  ],
  "336": [
    "GIMMICK_ODIN_SLASHED"
  ],
  "337": [
    "BAYONETTA_FINAL_TARGET_START"
  ],
  "338": [
    "BAYONETTA_FINAL_TARGET_DAMAGE"
  ],
  "339": [
    "BAYONETTA_FINAL_TARGET_START2"
  ],
  "340": [
    "BAYONETTA_FINAL_TARGET_DAMAGE2"
  ],
  "341": [
    "BAYONETTA_FINAL_TARGET_END"
  ],
  "342": [
    "KAMUI_PIERCE"
  ],
  "343": [
    "KAMUI_FINAL_TARGET_START"
  ],
  "344": [
    "KAMUI_FINAL_TARGET_DAMAGE"
  ],
  "345": [
    "KAMUI_FINAL_TARGET_END"
  ],
  "346": [
    "DEDEDE_FINAL_TARGET_START"
  ],
  "347": [
    "DEDEDE_FINAL_TARGET_DAMAGE"
  ],
  "348": [
    "DEDEDE_FINAL_TARGET_END"
  ],
  "349": [
    "FOX_FINAL_TARGET_START"
  ],
  "350": [
    "FOX_FINAL_TARGET_DAMAGE"
  ],
  "351": [
    "FOX_FINAL_TARGET_END"
  ],
  "352": [
    "FALCO_FINAL_TARGET_START"
  ],
  "353": [
    "FALCO_FINAL_TARGET_DAMAGE"
  ],
  "354": [
    "FALCO_FINAL_TARGET_END"
  ],
  "355": [
    "KROOL_FINAL_TARGET_START"
  ],
  "356": [
    "KROOL_FINAL_TARGET_DAMAGE"
  ],
  "357": [
    "KROOL_FINAL_TARGET_END"
  ],
  "358": [
    "GAOGAEN_FINAL_TARGET_START"
  ],
  "359": [
    "GAOGAEN_FINAL_TARGET_DAMAGE"
  ],
  "360": [
    "GAOGAEN_FINAL_TARGET_END"
  ],
  "361": [
    "WARIO_FINAL_TARGET_START"
  ],
  "362": [
    "WARIO_FINAL_TARGET_DAMAGE"
  ],
  "363": [
    "WARIO_FINAL_TARGET_END"
  ],
  "364": [
    "RIDLEY_FINAL_TARGET_START"
  ],
  "365": [
    "RIDLEY_FINAL_TARGET_DAMAGE"
  ],
  "366": [
    "RIDLEY_FINAL_TARGET_END"
  ],
  "367": [
    "ITEM_STARRING"
  ],
  "368": [
    "ITEM_STARRING_SHOOT"
  ],
  "369": [
    "CATCHED_RIDLEY"
  ],
  "370": [
    "DRAGGED_RIDLEY"
  ],
  "371": [
    "STABBED_RIDLEY"
  ],
  "372": [
    "STABBED_DAMAGE"
  ],
  "373": [
    "FREE_MOVE"
  ],
  "374": [
    "SWING_GAOGAEN_CATCHED"
  ],
  "375": [
    "SWING_GAOGAEN_THROWN"
  ],
  "376": [
    "SWING_GAOGAEN_ATTACH_ROPE"
  ],
  "377": [
    "SWING_GAOGAEN_RETURN"
  ],
  "378": [
    "SWING_GAOGAEN_LARIAT"
  ],
  "379": [
    "SWING_GAOGAEN_SHOULDER"
  ],
  "380": [
    "SWING_GAOGAEN_FAILURE"
  ],
  "381": [
    "FINAL_JUMP_END"
  ],
  "382": [
    "SHEIK_FINAL_CAPTURE"
  ],
  "383": [
    "LITTLEMAC_FINAL_DAMAGE_FLY"
  ],
  "384": [
    "LITTLEMAC_FINAL_DAMAGE"
  ],
  "385": [
    "PIKACHU_FINAL_DAMAGE_FLY"
  ],
  "386": [
    "KOOPA_FINAL_DAMAGE_FLY"
  ],
  "387": [
    "MIIFIGHTER_COUNTER_THROWN"
  ],
  "388": [
    "MIIFIGHTER_SUPLEX_CATCHED"
  ],
  "389": [
    "MIIFIGHTER_SUPLEX_THROWN"
  ],
  "390": [
    "MIIFIGHTER_SUPLEX_AIR_CAPTURED"
  ],
  "391": [
    "MIIFIGHTER_SUPLEX_AIR_FALL"
  ],
  "392": [
    "MIIFIGHTER_SUPLEX_AIR_LANDING"
  ],
  "393": [
    "MIISWORDSMAN_COUNTER_DAMAGE"
  ],
  "394": [
    "CAPTURE_PULLED_FISHINGROD"
  ],
  "395": [
    "CAPTURE_PULLED_OCTOPUS"
  ],
  "396": [
    "CAPTURE_WAIT_OCTOPUS"
  ],
  "397": [
    "ROULETTE"
  ],
  "398": [
    "ROULETTE_FURAFURA"
  ],
  "399": [
    "SIMON_FINAL_TARGET_START"
  ],
  "400": [
    "SIMON_FINAL_TARGET_DAMAGE"
  ],
  "401": [
    "SIMON_FINAL_TARGET_END"
  ],
  "402": [
    "CHROM_FINAL_TARGET_DAMAGE"
  ],
  "403": [
    "YOSHI_FINAL_TARGET_START"
  ],
  "404": [
    "YOSHI_FINAL_TARGET_DAMAGE"
  ],
  "405": [
    "YOSHI_FINAL_TARGET_END"
  ],
  "406": [
    "METAMON_OUT"
  ],
  "407": [
    "BOSS_ENTRY"
  ],
  "408": [
    "BOSS_DEAD"
  ],
  "409": [
    "SUICIDE_BOMB"
  ],
  "410": [
    "CLUNG_THROWN_BLANK_DIDDY"
  ],
  "411": [
    "PACKUN_FINAL_CAPTURE"
  ],
  "412": [
    "CAPTURE_JACK_WIRE"
  ],
  "413": [
    "JACK_FINAL_TARGET_START"
  ],
  "414": [
    "JACK_FINAL_TARGET_DAMAGE"
  ],
  "415": [
    "JACK_FINAL_TARGET_END"
  ],
  "416": [
    "BRAVE_FINAL_TARGET_START"
  ],
  "417": [
    "BRAVE_FINAL_TARGET_DAMAGE"
  ],
  "418": [
    "BRAVE_FINAL_TARGET_END"
  ],
  "419": [
    "DAMAGE_SLEEP_START"
  ],
  "420": [
    "DAMAGE_SLEEP"
  ],
  "421": [
    "DAMAGE_SLEEP_FALL"
  ],
  "422": [
    "DAMAGE_SLEEP_END"
  ],
  "423": [
    "SLEEP_START"
  ],
  "424": [
    "SLEEP"
  ],
  "425": [
    "SLEEP_FALL"
  ],
  "426": [
    "SLEEP_END"
  ],
  "427": [
    "BUDDY_FINAL_TARGET_START"
  ],
  "428": [
    "BUDDY_FINAL_TARGET_DAMAGE"
  ],
  "429": [
    "BUDDY_FINAL_TARGET_END"
  ],
  "430": [
    "DOLLY_SUPER_SPECIAL2_CAPTURE"
  ],
  "431": [
    "DOLLY_FINAL_TARGET_WAIT"
  ],
  "432": [
    "DOLLY_FINAL_TARGET_START"
  ],
  "433": [
    "DOLLY_FINAL_TARGET_DAMAGE"
  ],
  "434": [
    "DOLLY_FINAL_TARGET_END"
  ],
  "435": [
    "DOLLY_STAGE_DEAD"
  ],
  "436": [
    "CAPTURE_MASTER_SWORD"
  ],
  "437": [
    "MASTER_FINAL_TARGET_START"
  ],
  "438": [
    "MASTER_FINAL_TARGET_DAMAGE"
  ],
  "439": [
    "MASTER_FINAL_TARGET_END"
  ],
  "440": [
    "TANTAN_FINAL_TARGET_START"
  ],
  "441": [
    "TANTAN_FINAL_TARGET_DAMAGE"
  ],
  "442": [
    "TANTAN_FINAL_TARGET_END"
  ],
  "443": [
    "GIMMICK_JUMP_BOARD"
  ],
  "444": [
    "GIMMICK_JUMP_BOARD_JUMP"
  ],
  "445": [
    "DAMAGE_FLY_REFLECT_JUMP_BOARD"
  ],
  "446": [
    "CATCHED_PICKEL_TROLLEY"
  ],
  "447": [
    "CAPTURE_PULLED_PICKEL"
  ],
  "448": [
    "PICKEL_FINAL_TARGET_WAIT"
  ],
  "449": [
    "PICKEL_FINAL_TARGET_START"
  ],
  "450": [
    "PICKEL_FINAL_TARGET_DAMAGE"
  ],
  "451": [
    "PICKEL_FINAL_TARGET_END"
  ],
  "452": [
    "ELEMENT_FINAL_TARGET_START"
  ],
  "453": [
    "ELEMENT_FINAL_TARGET_DAMAGE"
  ],
  "454": [
    "ELEMENT_FINAL_TARGET_END"
  ],
  "455": [
    "FIST_DOWN"
  ],
  "456": [
    "FIST_DOWN2"
  ],
  "457": [
    "FIST_DOWN3"
  ],
  "458": [
    "DEMON_DIVED"
  ],
  "459": [
    "DEMON_FINAL_TARGET_START"
  ],
  "460": [
    "DEMON_FINAL_TARGET_DAMAGE"
  ],
  "461": [
    "DEMON_FINAL_TARGET_END"
  ],
  "462": [
    "EDGE_FINAL_TARGET_START"
  ],
  "463": [
    "EDGE_FINAL_TARGET_DAMAGE"
  ],
  "464": [
    "EDGE_FINAL_TARGET_END"
  ],
  "465": [
    "TRAIL_REBOUND"
  ],
  "466": [
    "CAPTURE_TRAIL_KEYHOLE"
  ],
  "467": [
    "TRAIL_FINAL_TARGET_START"
  ],
  "468": [
    "TRAIL_FINAL_TARGET_DAMAGE"
  ],
  "469": [
    "TRAIL_FINAL_TARGET_END"
  ],
  "470": [
    "STANDBY"
  ],
  "471": [
    "APPEAL"
  ],
  "472": [
    "SMASH_APPEAL"
  ],
  "473": [
    "ENTRY"
  ],
  "474": [
    "WIN"
  ],
  "475": [
    "EXTERN_HEAD",
    "LOSE"
  ],
  "476": [
    "COMMON_NUM",
    "SPECIAL_N"
  ],
  "477": [
    "SPECIAL_S"
  ],
  "478": [
    "SPECIAL_HI"
  ],
  "479": [
    "SPECIAL_LW"
  ],
  "480": [
    "FINAL"
  ]
};
const situationNames = {
  "0": [
    "GROUND"
  ],
  "1": [
    "CLIFF"
  ],
  "2": [
    "AIR"
  ],
  "3": [
    "WATER"
  ],
  "4": [
    "RESTRAINT"
  ],
  "5": [
    "OUTFIELD"
  ],
  "6": [
    "LADDER"
  ],
  "7": [
    "ODD"
  ]
};

// Plain-English common states supplement the native enum labels, rather than replacing their evidence.
// Beginner explanation: an engine name like WAIT is easier to understand as standing / idle.
const COMMON_ACTION_DESCRIPTIONS = Object.freeze({
  WAIT: 'Standing / idle', WALK: 'Walking', WALK_BRAKE: 'Slowing from a walk', DASH: 'Starting a dash',
  RUN: 'Running', RUN_BRAKE: 'Slowing from a run', TURN: 'Turning around', TURN_DASH: 'Turning into a dash',
  TURN_RUN: 'Turning while running', TURN_RUN_BRAKE: 'Braking after a running turn',
  JUMP_SQUAT: 'Preparing to jump', JUMP: 'Jumping', JUMP_AERIAL: 'Midair jump',
  FALL: 'Falling', FALL_AERIAL: 'Falling after an aerial action', FALL_SPECIAL: 'Helpless / special fall',
  SQUAT: 'Crouching', SQUAT_WAIT: 'Holding crouch', SQUAT_RV: 'Standing from crouch',
  LANDING: 'Landing', LANDING_LIGHT: 'Light landing', LANDING_ATTACK_AIR: 'Landing after an aerial attack',
  ATTACK: 'Ground attack', ATTACK_100: 'Rapid jab', ATTACK_DASH: 'Dash attack',
  ATTACK_S3: 'Side tilt', ATTACK_HI3: 'Up tilt', ATTACK_LW3: 'Down tilt', ATTACK_AIR: 'Aerial attack',
  ATTACK_S4: 'Forward smash', ATTACK_HI4: 'Up smash', ATTACK_LW4: 'Down smash',
  GUARD_ON: 'Raising shield', GUARD: 'Shielding', GUARD_OFF: 'Lowering shield', GUARD_DAMAGE: 'Shield stun',
  ESCAPE: 'Spot dodge', ESCAPE_F: 'Forward roll', ESCAPE_B: 'Backward roll', ESCAPE_AIR: 'Air dodge',
  DAMAGE: 'Taking damage / hitstun', DAMAGE_AIR: 'Airborne hitstun', DAMAGE_FLY: 'Launched / tumble',
  CATCH: 'Grab attempt', CATCH_WAIT: 'Holding a grabbed fighter', CATCH_ATTACK: 'Pummel', THROW: 'Throw',
  DEAD: 'KO / defeated', REBIRTH: 'Respawning', ENTRY: 'Entering the battle',
  SPECIAL_N: 'Neutral special', SPECIAL_S: 'Side special', SPECIAL_HI: 'Up special', SPECIAL_LW: 'Down special',
  CLIFF_CATCH: 'Grabbing the ledge', CLIFF_WAIT: 'Hanging on the ledge', CLIFF_CLIMB: 'Ledge get-up',
  CLIFF_ATTACK: 'Ledge attack', CLIFF_ESCAPE: 'Ledge roll', CLIFF_JUMP: 'Ledge jump'
});
const SITUATION_DESCRIPTIONS = Object.freeze({ GROUND: 'On the ground', CLIFF: 'At the ledge', AIR: 'Airborne',
  WATER: 'In water', RESTRAINT: 'Restrained', OUTFIELD: 'Outside the field', LADDER: 'On a ladder', ODD: 'Other engine situation' });

// Expands known direction abbreviations without inventing the meaning of character-specific phases.
// Beginner explanation: SPECIAL_N_LOOP becomes neutral special loop, while the native name stays inspectable.
function readableNativeName(nativeName) {
  return nativeName.toLowerCase()
    .replace(/^special_n(?=_|$)/, 'neutral_special')
    .replace(/^special_s(?=_|$)/, 'side_special')
    .replace(/^special_hi(?=_|$)/, 'up_special')
    .replace(/^special_lw(?=_|$)/, 'down_special')
    .replace(/_air_f(?=_|$)/g, '_forward_aerial')
    .replace(/_air_b(?=_|$)/g, '_back_aerial')
    .replace(/_air_hi(?=_|$)/g, '_up_aerial')
    .replace(/_air_lw(?=_|$)/g, '_down_aerial')
    .replace(/_air_n(?=_|$)/g, '_neutral_aerial')
    .replaceAll('_', ' ');
}

// Aliases and unknowns stay explicit; a numerical value is never forced to a convenient meaning.
function label(table, value, kind, descriptions = {}) {
  const names = table[value];
  if (!names) return `Unmapped ${kind} (native ID ${value}; meaning not verified)`;
  if (!Array.isArray(names)) return names;
  return names.map(name => descriptions[name] ?? readableNativeName(name)).join(' / ');
}

// Every decoded field retains its exact raw value and records where readable interpretation ends.
export function labelFighterObservation(sample) {
  const characterScopedStatuses = fighterStatusReference.fighterStatuses[sample.fighterKind] ?? {};
  const hasCharacterScopedStatus = Object.hasOwn(characterScopedStatuses, sample.statusKind);
  const selectedStatusTable = hasCharacterScopedStatus ? characterScopedStatuses : statusNames;
  const statusNativeNames = selectedStatusTable[sample.statusKind] ?? [];
  return { ...sample, fighterName: label(fighterNames, sample.fighterKind, 'fighter'),
    fighterMappingVerified: Object.hasOwn(fighterNames, sample.fighterKind),
    statusLabel: label(selectedStatusTable, sample.statusKind, 'action state', COMMON_ACTION_DESCRIPTIONS),
    statusNativeNames,
    statusMappingNote: statusNativeNames.length > 1 ? 'Native enum aliases; no single interpretation is assumed.'
      : hasCharacterScopedStatus ? 'Character-scoped native status mapping from the pinned SDK.'
      : statusNativeNames.length ? 'Common native status mapping from the pinned SDK.' : 'No verified character-scoped status mapping for this value.',
    situationLabel: label(situationNames, sample.situationKind, 'situation', SITUATION_DESCRIPTIONS),
    facingLabel: sample.facingDirection === -1 ? 'Facing left' : sample.facingDirection === 1 ? 'Facing right'
      : `Nonstandard facing value ${sample.facingDirection}`,
    ...describeMotionIdentifier(sample.motionIdentifier),
    fighterImageUrl: fighterAssetForKind(sample.fighterKind),
    imageAvailabilityNote: 'User-provided local reference art; missing media uses a labeled fallback. No redistribution license is implied.' };
}

