"use strict";
// Profiles describe original geometric caricatures, not extracted game sprites.
const BattleCanvas = (() => {
  const profiles = [
    ["Mario", "#e53032", "#245ccd", "cap moustache overalls"],
    ["Donkey Kong", "#865332", "#d93632", "ape tie"],
    ["Link", "#43a8cb", "#eac36b", "sword shield hair"],
    ["Samus", "#ed8b26", "#d33632", "armor cannon visor"],
    ["Dark Samus", "#243d62", "#41dded", "armor cannon visor"],
    ["Yoshi", "#65bd45", "#ed633d", "dinosaur snout shell"],
    ["Kirby", "#f598ba", "#d93765", "round"],
    ["Fox", "#cf9656", "#dadace", "animal ears tail jacket blaster"],
    ["Pikachu", "#ffdc38", "#b58230", "mouse ears lightning cheeks"],
    ["Luigi", "#39b34a", "#285aca", "cap moustache overalls tall"],
    ["Ness", "#eccc39", "#dc393b", "cap stripes backpack"],
    ["Captain Falcon", "#334ca3", "#f1bd32", "helmet visor scarf"],
    ["Jigglypuff", "#efb8d1", "#279fa6", "round ears tuft"],
    ["Peach", "#f291c0", "#efc95b", "dress crown hair"],
    ["Daisy", "#f5b52d", "#f7ede0", "dress crown hair flower"],
    ["Bowser", "#d1a638", "#4c9b4a", "dinosaur shell spikes horns"],
    ["Sheik", "#4e619a", "#eee8de", "ninja scarf"],
    ["Zelda", "#d9a9e5", "#d8b444", "dress crown hair"],
    ["Dr. Mario", "#f4f4ed", "#776b71", "moustache coat doctor"],
    ["Pichu", "#ffe548", "#493b37", "mouse ears lightning cheeks small"],
    ["Falco", "#4676c0", "#eee7db", "bird jacket blaster"],
    ["Marth", "#3148a2", "#62b5ef", "sword cape hair"],
    ["Lucina", "#263a83", "#3c75af", "sword cape hair tall"],
    ["Young Link", "#529e3c", "#e7bd61", "cap sword shield small"],
    ["Ganondorf", "#554773", "#cd733b", "cape armor hair jewel"],
    ["Mewtwo", "#d4cee5", "#9660ba", "animal tail tall"],
    ["Roy", "#335aac", "#ed6138", "sword cape hair spiky"],
    ["Chrom", "#394768", "#385ba2", "sword cape hair spiky"],
    ["Mr. Game & Watch", "#151d26", "#151d26", "flat cap"],
    ["Meta Knight", "#5765a2", "#d6dae4", "round mask wings sword"],
    ["Pit", "#f4ece1", "#6d4b32", "wings hair bow"],
    ["Dark Pit", "#3e354a", "#514239", "wings hair bow"],
    ["Zero Suit Samus", "#36a8dc", "#e8cc59", "hair ponytail blaster tall"],
    ["Wario", "#f3d42e", "#8851bc", "cap moustache overalls bulky"],
    ["Snake", "#596961", "#34433d", "headband beard blaster"],
    ["Ike", "#334c99", "#dd7838", "sword cape hair bulky"],
    ["Squirtle", "#6ec9de", "#b39355", "turtle shell tail"],
    ["Ivysaur", "#69b6a5", "#db658a", "quadruped plant"],
    ["Charizard", "#e99339", "#4a9ea4", "dinosaur wings flame horns"],
    ["Diddy Kong", "#9b6137", "#e63836", "animal cap tail stars"],
    ["Lucas", "#e65134", "#f4d553", "stripes hair spiky"],
    ["Sonic", "#276bdd", "#e94338", "animal spines gloves"],
    ["King Dedede", "#dd4745", "#e3bc42", "round robe cap hammer bird"],
    ["Olimar", "#ddd4a0", "#e9544e", "helmet antenna backpack small"],
    ["Lucario", "#4d9ac5", "#272d42", "animal ears tail spikes"],
    ["R.O.B.", "#dad8ce", "#b35953", "robot visor"],
    ["Toon Link", "#3caa53", "#ebcc55", "cap sword shield small"],
    ["Wolf", "#8c819b", "#59446a", "animal ears tail jacket blaster"],
    ["Villager", "#dd5645", "#714e37", "hair shirt pocket small"],
    ["Mega Man", "#40b7ee", "#2464b5", "helmet cannon armor small"],
    ["Wii Fit Trainer", "#55acc0", "#494b55", "hair ponytail pale tall"],
    ["Rosalina & Luma", "#76d6cc", "#f2dc81", "dress hair star tall"],
    ["Little Mac", "#394634", "#74bd4e", "boxer hair"],
    ["Greninja", "#36559a", "#e78ba5", "animal scarf frog"],
    ["Palutena", "#f4edd4", "#57bd83", "dress hair crown staff tall"],
    ["Pac-Man", "#ffdb31", "#ec5732", "pac gloves"],
    ["Robin", "#4b3656", "#e8e7de", "coat hair sword book"],
    ["Shulk", "#bb484b", "#edcb6d", "hair sword ring"],
    ["Bowser Jr.", "#e7c545", "#73ae49", "dinosaur shell tuft clown"],
    ["Duck Hunt", "#a8784a", "#4694ba", "quadruped ears bird"],
    ["Ryu", "#eee9da", "#db413a", "gi headband hair"],
    ["Ken", "#e34839", "#e6c266", "gi hair"],
    ["Cloud", "#34364d", "#f4d56d", "hair spiky buster"],
    ["Corrin", "#dddde6", "#d4d5e6", "armor hair sword horns"],
    ["Bayonetta", "#292535", "#b8b7d0", "hair glasses blaster tall"],
    ["Inkling", "#f3f1e3", "#f49b35", "tentacles goggles blaster"],
    ["Ridley", "#8661a5", "#d3bd90", "dinosaur wings tail horns tall"],
    ["Simon", "#a9824b", "#c7ad69", "hair headband whip bulky"],
    ["Richter", "#387aaf", "#665044", "hair headband whip"],
    ["King K. Rool", "#5e9b4b", "#e7c156", "dinosaur cape crown belly bulky"],
    ["Isabelle", "#e6ca63", "#84bf73", "animal ears tuft jacket small"],
    ["Incineroar", "#db4a3c", "#2e303b", "animal ears tail flame bulky"],
    ["Mii Brawler", "#db4c3d", "#584637", "hair gloves"],
    ["Mii Swordfighter", "#3f72d0", "#584637", "hair sword"],
    ["Mii Gunner", "#eab343", "#584637", "hair cannon"],
    ["Ice Climbers' Popo", "#65a9dc", "#e9decf", "hood hammer small"],
    ["Ice Climbers' Nana", "#ec8fac", "#e9decf", "hood hammer small"],
    ["Giga Bowser", "#b99a44", "#489947", "dinosaur shell spikes horns bulky"],
    ["Mii Brawler enemy", "#db4c3d", "#584637", "hair gloves"],
    ["Mii Swordfighter enemy", "#3f72d0", "#584637", "hair sword"],
    ["Mii Gunner enemy", "#eab343", "#584637", "hair cannon"],
    ["Piranha Plant", "#66a24b", "#dc514b", "plant pot"],
    ["Joker", "#272631", "#d34045", "coat hair mask"],
    ["Hero", "#8056b0", "#634835", "hair sword shield"],
    ["Banjo & Kazooie", "#ad773e", "#eec841", "animal backpack bear bulky"],
    ["Terry", "#d54139", "#eec965", "cap hair jacket gloves"],
    ["Byleth", "#383c53", "#669d94", "coat hair sword"],
    ["Min Min", "#79b450", "#e7b24c", "cap coils"],
    ["Steve", "#48adad", "#75543d", "block pickaxe"],
    ["Sephiroth", "#2d2b34", "#d7d9de", "coat hair sword wing tall"],
    ["Pyra", "#cb4c45", "#e45642", "armor hair sword jewel"],
    ["Mythra", "#eeeadd", "#e8cf61", "armor hair sword jewel"],
    ["Kazuya", "#53385e", "#292632", "gi hair spiky gloves"],
    ["Sora", "#d33e39", "#93613a", "hair spiky key shoes"],
  ];
  const aliases = new Map([[0x6f, 0x24], [0x70, 0x25], [0x71, 0x26], [0x72, 0x2b], [0x73, 0x5a], [0x74, 0x5b]]);
  function profile(kind) {
    return profiles[aliases.get(kind) ?? kind] || ["Unknown fighter", "#869bad", "#d9e1ea", "helmet"];
  }
  // Native StageID values, not the stage-select screen's ordering.
  // https://github.com/ultimate-research/skyline-smash/blob/master/src/lua_const.rs (StageID)
  const stageGroups = [
    [0, "Battlefield", "battle", 1], [2, "Big Battlefield", "battle", 0],
    [3, "Final Destination", "space", 1], [5, "Peachs Castle", "castle"],
    [8, "Kongo Jungle", "jungle"], [11, "Hyrule Castle", "castle"],
    [14, "Super Happy Tree", "dream"], [17, "Dream Land", "dream"],
    [20, "Saffron City", "city"], [23, "Mushroom Kingdom", "castle"],
    [26, "Princess Peachs Castle", "castle"], [29, "Rainbow Cruise", "dream"],
    [32, "Kongo Falls", "jungle"], [35, "Jungle Japes", "jungle"],
    [38, "Great Bay", "sea"], [41, "Temple", "castle"],
    [44, "Yoshis Story", "dream"], [47, "Yoshis Island Melee", "dream"],
    [50, "Fountainof Dreams", "dream"], [53, "Green Greens", "dream"],
    [56, "Corneria", "space"], [59, "Venom", "space"],
    [62, "Brinstar", "space"], [65, "Onett", "city"],
    [68, "Pokemon Stadium", "stadium"], [71, "BrinstarDepths", "space"],
    [74, "Fourside", "city"], [77, "BigBlue", "city"], [80, "MushroomKingdomII", "castle"],
    [83, "DelfinoPlaza", "sea"], [86, "YoshisIsland", "dream"], [89, "LylatCruise", "space"],
    [92, "BridgeofEldin", "castle"], [95, "Smashville", "city"], [98, "Skyworld", "dream"],
    [101, "CastleSiege", "castle"], [104, "WarioWareInc", "city"],
    [107, "Pokemon Stadium2", "stadium"], [110, "Halberd", "space"],
    [113, "ShadowMosesIsland", "castle"], [116, "NewPorkCity", "city"],
    [119, "Summit", "sea"], [122, "Norfair", "space"], [125, "Figure-8Circuit", "city"],
    [128, "FrigateOrpheon", "space"], [131, "DistantPlanet", "jungle"],
    [134, "MushroomyKingdom", "castle"], [137, "PortTownAeroDive", "city"],
    [140, "LuigisMansion", "castle"], [143, "PirateShip", "sea"],
    [146, "SpearPillar", "castle"], [149, "75m", "city"], [152, "MarioBros", "castle"],
    [155, "Hanenbow", "jungle"], [158, "GreenHillZone", "dream"],
    [161, "3DLand", "castle"], [164, "GoldenPlains", "dream"], [167, "PaperMario", "castle"],
    [170, "GerudoValley", "castle"], [173, "SpiritTrain", "city"],
    [176, "UnovaPokemonLeague", "stadium"], [179, "PrismTower", "city"],
    [182, "ArenaFerox", "castle"], [185, "ResetBombForest", "jungle"],
    [188, "TortimerIsland", "sea"], [191, "BoxingRing", "stadium"], [194, "BoxingRing", "stadium"],
    [197, "GaurPlain", "jungle"], [200, "LivingRoom", "city"], [203, "FindMii", "castle"],
    [206, "TomodachiLife", "city"], [209, "PictoChat2", "training"], [212, "WilyCastle", "castle"],
    [215, "Magicant", "dream"], [218, "DreamLandGB", "dream"], [221, "BalloonFight", "dream"],
    [224, "MuteCitySNES", "city"], [227, "MushroomKingdomU", "castle"], [230, "MarioGalaxy", "space"],
    [233, "MarioCircuit", "city"], [236, "Skyloft", "castle"], [239, "TheGreatCaveOffensive", "dream"],
    [242, "KalosPokemonLeague", "stadium"], [245, "Coliseum", "castle"], [248, "PalutenasTemple", "castle"],
    [251, "Gamer", "city"], [254, "GardenofHope", "jungle"], [257, "TownandCity", "city"],
    [260, "WiiFitStudio", "training"], [263, "WreckingCrew", "city"], [266, "Pilotwings", "sea"],
    [269, "WuhuIsland", "sea"], [272, "WindyHillZone", "dream"], [275, "Pac-Land", "dream"],
    [278, "FlatZoneX", "training"], [281, "DuckHunt", "jungle"], [284, "SuzakuCastle", "castle"],
    [287, "SuperMarioMaker", "castle"], [290, "Midgar", "city"], [293, "UmbraClockTower", "castle"],
    [296, "MorayTowers", "city"], [299, "DraculasCastle", "castle"], [302, "GreatPlateauTower", "castle"],
    [305, "NewDonkCityHall", "city"], [308, "Training", "training", 0],
    [311, "ShamFight", "training", 0], [328, "Mementos", "city"],
    [332, "YggdrasilsAltar", "castle"], [335, "SpiralMountain", "jungle"],
    [338, "KingofFightersStadium", "stadium"], [341, "GarregMachMonastery", "castle"],
    [344, "SpringStadium", "stadium"], [347, "Small Battlefield", "battle", 0],
    [348, "MinecraftWorld", "jungle"], [351, "NorthernCave", "space"],
    [355, "CloudSeaofAlrest", "sea"], [358, "MishimaDojo", "castle"], [361, "HollowBastion", "castle"],
  ];
  function stageInfo(id) {
    if (!Number.isInteger(id) || id < 0) return {name: "Unknown stage", theme: "space", form: "unknown"};
    for (const [base, name, theme, variants = 2] of stageGroups) {
      if (id >= base && id <= base + variants) {
        const form = id === base ? "normal" : id === base + 1 ? "omega" : "battlefield";
        return {name, theme, form};
      }
    }
    return {name: id == null ? "Unknown stage" : `Stage ${id}`, theme: "space", form: "unknown"};
  }
  function interpolateFighter(before, after, amount) {
    const result = {...before, x: before.x + (after.x - before.x) * amount,
      y: before.y + (after.y - before.y) * amount};
    if (before.motion === after.motion && before.status === after.status &&
        !before.stopped && !before.damage_stop && Number.isFinite(before.frame) &&
        Number.isFinite(after.frame) && after.frame >= before.frame) {
      result.frame = before.frame + (after.frame - before.frame) * amount;
    }
    return result;
  }
  const viewport = {width:800, height:450};
  function camera(points, info = stageInfo(null)) {
    const valid = points.filter(p => Number.isFinite(p.x) && Number.isFinite(p.y));
    const wide = info.name === "Big Battlefield";
    const half = wide ? 115 : 90;
    const left = Math.min(-half, ...valid.map(p => p.x - 18));
    const right = Math.max(half, ...valid.map(p => p.x + 18));
    const bottom = Math.min(-20, ...valid.map(p => p.y - 12));
    const top = Math.max(wide ? 105 : 70, ...valid.map(p => p.y + (p.height || 24) + 12));
    const scale = Math.min(3.7, 720 / (right - left), 320 / (top - bottom));
    return {scale, centerX:(left+right)/2, centerY:(top+bottom)/2,
      x: value => 400 + (value - (left + right) / 2) * scale,
      y: value => 208 - (value - (top + bottom) / 2) * scale};
  }
  // Approximate visual heights in world units, not gameplay collision dimensions.
  const heights = [18,26,24,25,25,19,12,20,13,21,15,25,13,24,24,30,24,24,18,10,
    22,25,24,16,28,26,24,25,18,13,22,22,25,20,25,26,12,14,28,15,15,16,24,12,24,24,
    16,23,15,17,25,28,23,23,27,16,24,24,20,15,24,24,26,25,27,19,32,26,25,30,15,26,
    22,22,22,15,15,36,22,22,22,23,24,24,26,24,25,24,24,19,24,30,25,24];
  const designs = {
    Mario:{hair:"#593c28",pants:"#245ccd",gloves:"#fff8e9"},
    "Donkey Kong":{skin:"#caa277",muzzle:"#d8b389"}, Link:{hair:"#ddb762",pants:"#e4d9bf",boots:"#775438"},
    Samus:{boots:"#d45924",gloves:"#d98220"}, "Dark Samus":{boots:"#243d62"},
    Yoshi:{muzzle:"#65bd45",boots:"#ec743a"}, Fox:{skin:"#cf9656",hair:"#cf9656",pants:"#57804e",boots:"#b0b5b2"},
    Pikachu:{skin:"#ffdc38"}, Luigi:{hair:"#593c28",pants:"#285aca",gloves:"#fff8e9"},
    Ness:{hair:"#382f31",pants:"#3461a7",boots:"#c63d35"}, "Captain Falcon":{skin:"#efc59e",gloves:"#e4ae35",boots:"#e4ae35"},
    Peach:{hair:"#e9c25e",gloves:"#fff3dd"}, Daisy:{hair:"#995c30",gloves:"#fff3dd"},
    Bowser:{hair:"#c44429",skin:"#d7ac42",muzzle:"#edcf88"}, Sheik:{hair:"#dbcaa1",pants:"#4c5675"},
    Zelda:{hair:"#b49454",pants:"#f4eddb"}, "Dr. Mario":{hair:"#593c28",pants:"#dddde4",gloves:"#fff8e9"},
    Pichu:{skin:"#ffe548"}, Falco:{skin:"#4676c0",pants:"#52566c",boots:"#b1b7be"},
    Marth:{hair:"#30467e",pants:"#e1d7c5",boots:"#45383e"}, Lucina:{hair:"#273858",pants:"#35476d",boots:"#423544"},
    "Young Link":{hair:"#d9b661",pants:"#e6d4b5",boots:"#7b5139"}, Ganondorf:{hair:"#b65332",skin:"#849172",pants:"#3b3542",boots:"#5e5668"},
    Mewtwo:{skin:"#d4cee5",muzzle:"#d4cee5"}, Roy:{hair:"#bb442d",pants:"#e5e0cf"}, Chrom:{hair:"#303849",pants:"#344454"},
    Pit:{hair:"#684638",pants:"#f4ece1",boots:"#7c542f"}, "Dark Pit":{hair:"#302c34",pants:"#3e354a",boots:"#684c36"},
    "Zero Suit Samus":{hair:"#e8cc59",boots:"#ca4e72"}, Wario:{hair:"#513b29",pants:"#8851bc",gloves:"#fff4dc",boots:"#52a534"},
    Snake:{hair:"#4d392d",pants:"#4b5b53",gloves:"#303b34",boots:"#303b34"}, Ike:{hair:"#273e74",pants:"#dccba1",boots:"#845235"},
    Squirtle:{skin:"#6ec9de",muzzle:"#6ec9de"},     "Diddy Kong":{skin:"#d7af7f",muzzle:"#d7af7f"}, Lucas:{hair:"#f2d453",pants:"#3e67b3",boots:"#b14b35"},
    Sonic:{skin:"#e9c49b",muzzle:"#e9c49b",gloves:"#f7f3e9",boots:"#e94338"},
    Olimar:{skin:"#e7c7aa",boots:"#a6633f"}, Lucario:{skin:"#4d9ac5",muzzle:"#272d42"},
    "Toon Link":{hair:"#e1c16a",pants:"#e6d4b5",boots:"#745136"}, Wolf:{skin:"#9b95ad",pants:"#403943",boots:"#8a8499"},
    Villager:{hair:"#684434",pants:"#343b40",boots:"#4286bd"}, "Mega Man":{hair:"#37333a",skin:"#edc9aa",boots:"#2464b5",gloves:"#2464b5"},
    "Wii Fit Trainer":{hair:"#54463e",skin:"#eceeeb",pants:"#383f49",boots:"#eceeeb"},
    "Rosalina & Luma":{hair:"#f2dc81",gloves:"#eeeada"}, "Little Mac":{hair:"#282e28",skin:"#d4a57c",pants:"#252d2c",gloves:"#74bd4e",boots:"#3d4840"},
    Greninja:{skin:"#36559a",muzzle:"#d4d590"}, Palutena:{hair:"#57bd83",boots:"#a78c37"},
    Robin:{hair:"#e8e7de",pants:"#34313d"}, Shulk:{hair:"#edcb6d",pants:"#343941"},
    Ryu:{hair:"#3e2c27",gloves:"#bc352d",boots:"#e7b68c"}, Ken:{hair:"#e6c266",gloves:"#b54031",boots:"#e7b68c"},
    Cloud:{hair:"#f2d56e",pants:"#34364d",boots:"#403a40",gloves:"#403a40"}, Corrin:{hair:"#dfdde1",pants:"#77788a",boots:"#edc9aa"},
    Bayonetta:{hair:"#24222d",gloves:"#292535",boots:"#b94749"}, Inkling:{hair:"#f49b35",pants:"#34343a",boots:"#f7df9b"},
    Ridley:{skin:"#8661a5",muzzle:"#d3bd90"}, Simon:{hair:"#c09a63",pants:"#5c4235",boots:"#70543b"},
    Richter:{hair:"#634834",pants:"#dae4e4",boots:"#66483a"}, Isabelle:{skin:"#e6ca63",hair:"#e6ca63",pants:"#76633e"},
    Incineroar:{skin:"#db4a3c",muzzle:"#c8b9ad",boots:"#2e303b"},
    "Mii Brawler":{hair:"#584637",pants:"#333748",gloves:"#e7e7dd"},
    "Mii Swordfighter":{hair:"#584637",pants:"#333748"}, "Mii Gunner":{hair:"#584637",pants:"#333748"},
    Joker:{hair:"#24252c",pants:"#272631",gloves:"#d34045"}, Hero:{hair:"#695145",pants:"#5a7356",boots:"#735340"},
    "Banjo & Kazooie":{skin:"#e0bd88",pants:"#eec841"}, Terry:{hair:"#eec965",pants:"#356db8",gloves:"#34383d",boots:"#d54139"},
    Byleth:{hair:"#547f74",pants:"#252d3b"}, "Min Min":{hair:"#e7b24c",pants:"#333c38",boots:"#db7540"},
    Sephiroth:{hair:"#d3d5dc",pants:"#2d2b34",boots:"#2d2b34"}, Pyra:{hair:"#e45642",pants:"#eee9d5",boots:"#cb4c45"},
    Mythra:{hair:"#e8cf61",pants:"#eeeadd",boots:"#eeeadd"}, Kazuya:{hair:"#292632",skin:"#c39a7b",pants:"#efe8df",gloves:"#b54443"},
    Sora:{hair:"#956039",pants:"#343841",gloves:"#e8e7e0",boots:"#f2ce51"},
  };
  function appearance(kind) {
    const index = aliases.get(kind) ?? kind;
    const [name, body, accent, features] = profile(kind);
    const traits = new Set(features.split(" "));
    const rig = traits.has("round") || traits.has("pac") ? "round" : traits.has("quadruped") ? "quadruped" :
      traits.has("plant") ? "plant" : traits.has("robot") ? "robot" : traits.has("block") ? "block" :
      traits.has("mouse") ? "mouse" : traits.has("dinosaur") || traits.has("turtle") || traits.has("ape") ? "creature" : "human";
    const width = traits.has("bulky") || traits.has("ape") ? 1.35 : traits.has("tall") || traits.has("ninja") ? 0.82 : 1;
    const design = designs[name.replace(/ enemy$/,"")] || {};
    return {name,body,accent,traits,rig,width,height:heights[index] || 22,
      hair:design.hair || accent, skin:design.skin || "#f2cca4", pants:design.pants || body,
      gloves:design.gloves, boots:design.boots || "#493d3c", muzzle:design.muzzle || body};
  }
  function fighterMetrics(f) {
    const art = appearance(f.kind);
    const scale = Number.isFinite(f.battle?.scale) && f.battle.scale > 0 ? Math.min(3,f.battle.scale) : 1;
    return {...art,height:art.height*scale};
  }
  const motions = new Map();
  for (const name of ["attack_air_n","attack_air_f","attack_air_b","attack_air_hi","attack_air_lw",
    "attack_s3_s","attack_hi3","attack_lw3","attack_s4_s","attack_hi4","attack_lw4",
    "special_hi","special_air_hi","special_lw","special_air_lw"]) {
    let crc=0xffffffff;
    for(const char of name) {crc^=char.charCodeAt(0);for(let i=0;i<8;i++)crc=(crc>>>1)^((crc&1)?0xedb88320:0);}
    motions.set(`0x${(BigInt(name.length)<<32n | BigInt((crc^0xffffffff)>>>0)).toString(16)}`,name);
  }
  function pose(f, frame) {
    const knownStatus = {0x74:"Pass Fall",0x75:"Cliff Catch Move",0x76:"Cliff Catch",0x77:"Cliff Wait",
      0x78:"Cliff Attack",0x79:"Cliff Climb",0x7a:"Cliff Escape",0x7b:"Cliff Jump",0x7c:"Cliff Jump",0x7d:"Cliff Jump"};
    const state = knownStatus[f.status] || f.status_name || "";
    const speed = Number.isFinite(f.vx) ? Math.abs(f.vx) : 0;
    const stopped = f.stopped === true || f.damage_stop === true;
    const motionFrame = Number.isFinite(f.frame) ? f.frame : frame;
    const art = appearance(f.kind);
    const cadence = art.rig === "quadruped" ? 0.7 : art.height > 26 ? 0.38 : art.height < 16 ? 0.75 : 0.5;
    const phase = Math.sin(motionFrame * cadence);
    const run = /run|dash|walk/i.test(state);
    const air = /jump|fall|fly/i.test(state) || f.situation === 1;
    const guard = /guard|shield/i.test(state);
    const hit = /damage|hitstun/i.test(state) || (Number.isFinite(f.reaction) && f.reaction > 0);
    const attack = /attack|special|catch|throw/i.test(state) || f.battle?.active_attacks > 0;
    const crouch = /squat|crouch|landing/i.test(state);
    const dodge = /escape|dodge|roll/i.test(state);
    const ledge = /cliff (?:wait|catch)|ledge/i.test(state);
    const spin = /attack_air_n/.test(motions.get(String(f.motion).toLowerCase()) || "") && [6,12,29,41,55].includes(f.kind);
    const end = Number.isFinite(f.battle?.motion_end) && f.battle.motion_end > 0 ? f.battle.motion_end : 36;
    const progress = Math.max(0, Math.min(1, motionFrame / end));
    const swing = Math.sin(progress * Math.PI);
    const stride = run ? phase * Math.min(12, 4 + speed * 2) : air ? 6 : 0;
    const motion = motions.get(String(f.motion).toLowerCase()) || state;
    const tilt = /(?:attack|special)(?:[ _]*air)?[ _]*hi/i.test(motion) ? -2.6 :
      /(?:attack|special)(?:[ _]*air)?[ _]*lw/i.test(motion) ? -0.4 :
      /attack_air_b/i.test(motion) ? 1.3 : -1.5;
    return {stride, arm: ledge ? -2.8 : hit ? -2 : dodge ? -1.9 : attack ? tilt * swing - 0.25 : guard ? -0.8 : air ? -0.7 : -stride / 14,
      lean: hit ? -0.45 : dodge ? -0.65 * Math.sin(progress * Math.PI * 2) : attack ? swing * 0.18 : run ? Math.min(0.32, speed * 0.06) : 0,
      sx: guard ? 1.08 : crouch ? 1.12 : air ? 0.94 : 1 + Math.abs(stride) * 0.004,
      sy: crouch ? 0.68 : guard ? 0.84 : air ? 1.03 + Math.min(0.12, Math.abs(Number.isFinite(f.vy) ? f.vy : 0) * 0.02) : 1 - Math.abs(stride) * 0.004,
      bob: ledge ? 25 : run ? -Math.abs(phase) * 3 : !attack && !hit && !stopped && !guard ? Math.sin(motionFrame * 0.09) * 0.6 : 0,
      alpha: dodge ? 0.5 : 1, rotation:spin ? progress*Math.PI*2 : 0, attack, swing};
  }
  function drawFighter(ctx, f, x, y, frame) {
    const art = appearance(f.kind);
    const [name, body, accent] = profile(f.kind);
    const has = (trait) => art.traits.has(trait);
    const p = pose(f, frame);
    const skin = art.skin;
    const outline = "#202534";
    const boots = art.boots;
    function ellipse(x, y, rx, ry, color) {
      ctx.beginPath(); ctx.ellipse(x, y, rx, ry, 0, 0, Math.PI * 2);
      ctx.fillStyle = color; ctx.fill(); ctx.strokeStyle = outline; ctx.lineWidth = 1.2; ctx.stroke();
    }
    function poly(points, color) {
      ctx.beginPath(); points.forEach(([x, y], i) => i ? ctx.lineTo(x, y) : ctx.moveTo(x, y));
      ctx.closePath(); ctx.fillStyle = color; ctx.fill(); ctx.strokeStyle = outline; ctx.lineWidth = 1.2; ctx.stroke();
    }
    function box(x, y, w, h, color) {
      ctx.beginPath(); ctx.roundRect(x, y, w, h, 3); ctx.fillStyle = color; ctx.fill();
      ctx.strokeStyle = outline; ctx.lineWidth = 1.2; ctx.stroke();
    }
    function limb(x, y, angle, color, glove = false) {
      ctx.save(); ctx.translate(x, y); ctx.rotate(angle); box(-3.5, 0, 7, 10, color);
      ctx.translate(0,9); ctx.rotate(p.attack ? -0.6 + p.swing * 0.7 : -0.2);
      box(-3,0,6,9,color);
      ellipse(0,10,glove ? 6 : 4,4,art.gloves || (glove ? "#f3f0e5" : skin)); ctx.restore();
    }
    ctx.save(); ctx.translate(x, y + p.bob * art.height / 62);
    ctx.globalAlpha *= p.alpha;
    ctx.scale((Number.isFinite(f.facing) && f.facing < 0 ? -1 : 1) * p.sx, p.sy);
    ctx.rotate(p.lean);
    if (p.rotation) {ctx.translate(0,-art.height*0.5);ctx.rotate(p.rotation);ctx.translate(0,art.height*0.5);}
    const nativeScale = Number.isFinite(f.battle?.scale) && f.battle.scale > 0 ? Math.min(3, f.battle.scale) : 1;
    const silhouetteHeight = art.rig === "round" ? 48 : art.rig === "mouse" ? 76 : has("spiky") ? 69 : 62;
    const size = art.height / silhouetteHeight;
    ctx.scale(size * art.width * nativeScale, size * nativeScale);
    if (name === "King Dedede") {
      poly([[-22,-42],[-29,-7],[27,-7],[21,-42]], body);
      ellipse(0,-22,25,24,body); ellipse(4,-20,16,19,"#f4ddac");
      box(-24,-12,48,8,"#f3eee1");
    }
    if (name === "Terry") { box(-11,-30,22,17,"#f1eee4"); box(-11,-35,6,23,body); box(6,-35,6,23,body); }
    if (["Samus","Dark Samus","Mega Man"].includes(name)) {
      const mega=name === "Mega Man", dark=name === "Dark Samus";
      for(const side of [-1,1]) {
        ctx.save();ctx.translate(side*7,-23);ctx.rotate(side*p.stride/22);
        box(-5,0,10,21,mega?accent:body);ellipse(3,21,8,4,boots);ctx.restore();
        ellipse(side*13,-39,mega?7:10,mega?7:10,mega?accent:body);
      }
      poly([[-12,-42],[12,-42],[9,-19],[-9,-19]],body);
      if(!mega) {poly([[-12,-41],[12,-41],[9,-33],[-9,-33]],dark?accent:"#bd3b30");box(-8,-26,16,4,accent);}
      ellipse(0,-51,14,13,mega?accent:body);
      poly([[-10,-54],[12,-54],[8,-46],[-8,-47]],mega?skin:dark?"#53e4ec":"#7bd77f");
      if(mega) {box(-13,-57,5,17,body);box(9,-57,5,17,body);ellipse(4,-50,2,3,"#273344");}
      ctx.save();ctx.translate(14,-38);ctx.rotate(p.arm);box(-6,1,12,21,mega?accent:dark?"#1a2e48":"#32816a");ellipse(0,23,7,4,"#182c35");ctx.restore();
      limb(-14,-37,-p.arm,body,true);
      if(dark) for(const [sx,sy] of [[-8,-39],[7,-28],[-12,-50],[12,-15]])ellipse(sx,sy,2,3,accent);
      ctx.restore();return;
    }
    if (name === "Mewtwo") {
      ctx.strokeStyle=accent;ctx.lineWidth=9;ctx.lineCap="round";ctx.beginPath();ctx.moveTo(-8,-16);ctx.bezierCurveTo(-32,-8,-44,-37,-30,-51);ctx.stroke();
      ellipse(0,-26,10,17,body);ellipse(3,-48,12,13,body);
      poly([[-9,-54],[-10,-65],[-3,-57]],body);poly([[7,-57],[13,-65],[13,-51]],body);
      ellipse(12,-44,7,5,body);ellipse(7,-50,3,2,"#744493");
      for(const side of [-1,1]) {ellipse(side*9,-7,8,6,body);limb(side*10,-34,side*p.arm,body);}
      ctx.restore();return;
    }
    if (name === "Mr. Game & Watch") {
      ellipse(0,-24,12,18,body);ellipse(0,-48,12,12,body);ellipse(14,-47,8,4,body);
      box(-12,-60,24,5,body);box(-7,-65,14,7,body);
      for(const side of [-1,1]) {ctx.save();ctx.translate(side*7,-13);ctx.rotate(side*p.stride/18);box(-3,0,6,12,body);ellipse(3,12,8,3,body);ctx.restore();limb(side*12,-34,side*p.arm,body);}
      ctx.restore();return;
    }
    if (art.rig === "round") {
      const dedede=name === "King Dedede", meta=name === "Meta Knight", pac=name === "Pac-Man";
      const radius=dedede?25:21;
      ellipse(-10+p.stride/2,-4,11,5,accent);ellipse(12-p.stride/2,-4,11,5,accent);
      if(meta) {poly([[-12,-30],[-34,-52],[-29,-12],[-10,-6]],"#7765a1");poly([[12,-30],[34,-52],[29,-12],[10,-6]],"#7765a1");}
      ellipse(0,-25,radius,22,dedede?"#3b73aa":body);
      if(dedede) {poly([[-24,-40],[-28,-10],[-16,-9],[-10,-40]],body);poly([[14,-40],[26,-10],[17,-9],[10,-40]],body);ellipse(4,-22,17,18,"#efe0ab");box(-26,-10,52,6,"#f5ede0");ellipse(0,-46,24,5,"#f5ede0");ellipse(0,-50,19,9,body);}
      ctx.save();ctx.translate(18,-27);ctx.rotate(p.arm);ellipse(0,7,7,10,body);
      if(dedede) {box(-3,-30,6,40,"#99653c");box(-15,-44,30,22,"#d1a54d");}
      if(meta) {poly([[0,0],[5,0],[4,-38],[1,-44]],"#e8d99a");box(-5,-1,14,4,"#d3aa51");}
      ctx.restore();ellipse(-21,-25,7,9,body);
      if(dedede) {ellipse(-3,-38,5,7,"#f8f2df");ellipse(9,-38,5,7,"#f8f2df");ellipse(-1,-37,2,4,"#243447");ellipse(11,-37,2,4,"#243447");ellipse(13,-28,10,4,"#e0ac3a");}
      if(meta) {ellipse(2,-28,18,16,"#d8dce5");box(-12,-31,28,7,"#26304e");ellipse(-4,-28,3,2,"#ffdc65");ellipse(9,-28,3,2,"#ffdc65");}
      else if(pac) {poly([[4,-26],[23,-38],[23,-13]],"#192132");ellipse(1,-34,2,4,"#192132");}
      else if(!dedede) {
        for(const ex of [-5,7]) {ellipse(ex,-31,3,6,name === "Jigglypuff"?"#298c9e":"#24346d");ellipse(ex,-34,1.3,2,"#ffffff");}
        ellipse(-13,-23,4,2,"#e778a4");ellipse(14,-23,4,2,"#e778a4");
        if(dedede) ellipse(11,-26,9,4,"#e0ac3a");else ellipse(2,-19,2,1.5,"#9d375a");
        if(name === "Jigglypuff") {poly([[-16,-42],[-15,-55],[-4,-44]],body);poly([[9,-44],[18,-55],[20,-41]],body);ellipse(0,-47,5,7,body);}
      }
      ctx.restore();return;
    }
    if (art.rig === "block") {
      for(const side of [-1,1]) {ctx.save();ctx.translate(side*6,-20);ctx.rotate(side*p.stride/20);box(-4,0,8,19,"#3e4489");ctx.restore();}
      box(-11,-40,22,22,body);box(-12,-62,24,22,"#ba8b67");box(-12,-62,24,6,accent);box(-12,-59,5,13,accent);
      box(-7,-52,4,3,"#dddfe6");box(4,-52,4,3,"#dddfe6");box(-4,-46,11,4,accent);
      limb(-14,-39,-p.arm,body);limb(14,-39,p.arm,body);ctx.restore();return;
    }
    if (["Bowser","Giga Bowser","King K. Rool","Charizard","Ridley","Yoshi"].includes(name)) {
      const bowser=/Bowser/.test(name), krool=name === "King K. Rool", yoshi=name === "Yoshi", dragon=["Charizard","Ridley"].includes(name);
      if(dragon) {poly([[-5,-41],[-39,-61],[-31,-18],[-9,-26]],accent);poly([[6,-42],[34,-62],[31,-18],[9,-27]],accent);}
      if(bowser||yoshi) {ellipse(-10,-27,bowser?20:12,bowser?23:15,accent);if(bowser)for(let i=0;i<4;i++)poly([[-25,-43+i*10],[-35,-39+i*10],[-24,-34+i*10]],"#eee6cf");}
      if(krool)poly([[-12,-44],[-28,-8],[5,-8],[11,-43]],"#c43f39");
      if(!yoshi) {ctx.strokeStyle=body;ctx.lineWidth=7;ctx.beginPath();ctx.moveTo(-8,-12);ctx.quadraticCurveTo(-25,-7,-39,-20);ctx.stroke();}
      ellipse(0,-26,krool?22:bowser?23:yoshi?13:14,krool?24:bowser?22:20,body);
      ellipse(7,-25,krool?15:12,krool?19:15,krool?"#e7c156":"#f1dca6");
      ellipse(3,-47,yoshi?13:16,13,body);ellipse(17,-42,yoshi?16:13,9,yoshi?body:art.muzzle);
      ellipse(10,-52,5,7,"#f6eee0");ellipse(12,-52,2,4,"#222e35");ellipse(26,-44,2,1.5,"#283a32");
      if(bowser) {poly([[-8,-56],[-14,-68],[-2,-59]],"#f2e9d6");poly([[10,-57],[15,-68],[17,-53]],"#f2e9d6");poly([[-10,-56],[-6,-67],[0,-59],[5,-65],[11,-56]],"#c44429");}
      if(krool)poly([[-7,-57],[-9,-67],[-2,-62],[4,-71],[10,-62],[16,-67],[15,-57]],"#e7c156");
      if(dragon) {poly([[-5,-56],[-12,-66],[1,-58]],body);poly([[9,-56],[15,-67],[17,-51]],body);}
      for(const side of [-1,1]) {ellipse(side*12+p.stride*side/3,-3,10,5,yoshi?boots:body);limb(side*15,-35,side*p.arm,body);}
      if(name === "Charizard")poly([[-37,-19],[-45,-35],[-38,-30],[-34,-40],[-30,-25]],"#ffb139");
      ctx.restore();return;
    }
    if (art.rig === "quadruped") {
      for(const side of [-1,1]) for(const leg of [-16,12]) {
        ctx.save();ctx.translate(leg,-13);ctx.rotate(side*p.stride/16);
        box(-4,0,8,12,body);ellipse(2,12,6,3,accent);ctx.restore();
      }
      ellipse(-2,-22,24,13,body);ellipse(20,-30,14,12,body);
      ellipse(30,-26,9,6,accent);ellipse(24,-34,2,3,"#182333");
      if(has("plant")) {poly([[-20,-28],[-33,-46],[-8,-37],[13,-49],[20,-28]],"#469957");ellipse(-2,-43,13,10,accent);poly([[-10,-46],[-5,-54],[1,-47],[8,-52],[9,-43]],accent);poly([[12,-37],[15,-46],[20,-39]],body);ellipse(23,-34,3,4,"#d65569");ellipse(-15,-20,4,3,"#428a80");}
      if(has("ears")) {ellipse(13,-33,5,12,accent);ellipse(25,-34,5,12,accent);}
      if(has("bird")) {ellipse(-8,-18,6,5,"#70442e");ellipse(-4,-43,12,8,"#71513e");ellipse(3,-47,8,7,"#43915e");poly([[8,-47],[22,-44],[8,-40]],"#efc357");ellipse(7,-48,1.5,2,"#182333");}
      ctx.restore();return;
    }
    if (["Pikachu","Pichu","Squirtle","Sonic","Lucario","Greninja","Incineroar","Isabelle","Donkey Kong","Diddy Kong","Banjo & Kazooie"].includes(name)) {
      const mouse=art.rig === "mouse", sonic=name === "Sonic", ape=has("ape")||name === "Diddy Kong", squirtle=name === "Squirtle";
      if(squirtle) {ellipse(-9,-24,16,18,"#966d43");ellipse(-12,-25,12,14,"#bd934d");}
      if(has("tail")||mouse||name === "Banjo & Kazooie") {
        if(mouse)poly([[-8,-18],[-22,-24],[-17,-34],[-31,-42],[-37,-34],[-24,-29],[-28,-20],[-10,-11]],accent);
        else {ctx.strokeStyle=sonic?body:accent;ctx.lineWidth=5;ctx.beginPath();ctx.moveTo(-9,-16);ctx.bezierCurveTo(-25,-6,-34,-22,-24,-33);ctx.stroke();}
      }
      if(sonic)for(let i=0;i<3;i++)poly([[-9,-51+i*9],[-29,-40+i*8],[-10,-34+i*8]],body);
      if(name === "Banjo & Kazooie") {box(-22,-37,13,25,"#315aac");ellipse(-18,-43,7,10,"#d94735");poly([[-21,-47],[-33,-43],[-21,-40]],"#efc956");}
      ellipse(0,-24,ape?19:mouse?17:13,ape?20:17,body);
      if(sonic||squirtle||name === "Lucario"||name === "Banjo & Kazooie")ellipse(5,-24,9,13,sonic?skin:squirtle?"#e9d3a5":name === "Lucario"?"#e0d2a1":skin);
      if(ape)ellipse(2,-21,12,15,skin);
      if(name === "Isabelle") {poly([[-11,-35],[11,-35],[14,-18],[-12,-18]],accent);box(-11,-17,24,8,"#76633e");}
      if(name === "Incineroar") {for(let i=0;i<3;i++)box(-13,-36+i*10,26,4,accent);poly([[-15,-15],[-18,-22],[-5,-19],[0,-25],[7,-19],[17,-23],[14,-14]],"#f7ac35");}
      ellipse(2,-46,mouse?17:ape?17:14,mouse?15:14,body);
      if(ape) {ellipse(5,-45,11,10,skin);ellipse(13,-39,10,6,skin);}
      else if(sonic) {ellipse(8,-40,12,7,skin);ellipse(14,-43,3,2,"#222a37");}
      else if(!mouse)ellipse(15,-41,9,6,art.muzzle);
      if(mouse) {poly([[-10,-54],[-16,-75],[-2,-58]],body);poly([[7,-56],[17,-75],[18,-48]],body);poly([[-15,-70],[-16,-75],[-9,-68]],"#30333a");poly([[14,-69],[17,-75],[17,-64]],"#30333a");}
      else if(name === "Isabelle") {ellipse(-12,-42,6,14,body);ellipse(17,-42,6,14,body);ellipse(1,-61,8,8,body);box(-6,-60,13,3,"#d64242");}
      else if(sonic||name === "Lucario"||name === "Incineroar") {poly([[-11,-53],[-14,-67],[-3,-55]],body);poly([[7,-55],[14,-65],[15,-48]],body);}
      if(name === "Greninja") {poly([[-13,-50],[-28,-65],[-4,-56]],body);poly([[8,-53],[28,-61],[15,-43]],body);box(-10,-37,24,6,accent);poly([[-8,-35],[-30,-30],[-28,-23],[-6,-30]],accent);}
      if(squirtle)ellipse(7,-46,4,6,"#674144");else for(const ex of mouse?[-5,9]:[7])ellipse(ex,-48,2.5,4,"#1d2934");
      if(mouse) {ellipse(-12,-39,4,3,"#df4947");ellipse(17,-39,4,3,"#df4947");}
      if(has("tie"))poly([[0,-34],[5,-30],[6,-15],[0,-11],[-4,-17]],accent);
      if(name === "Diddy Kong") {ellipse(0,-59,14,5,accent);box(0,-60,23,3,accent);box(-12,-31,24,16,accent);poly([[0,-29],[2,-24],[7,-23],[3,-20],[4,-15],[0,-18],[-4,-15],[-3,-20],[-7,-23],[-2,-24]],"#f9d15d");}
      for(const side of [-1,1]) {ellipse(side*9+side*p.stride/3,-3,mouse||ape?9:8,4,mouse?body:boots);limb(side*(ape?18:13),-32,side*p.arm,body,sonic);}
      if(sonic)for(const side of [-1,1])box(side*9-6,-5,12,2,"#f4eee4");
      if(name === "Lucario")poly([[0,-29],[5,-34],[6,-25]],"#e9e5d9");
      ctx.restore();return;
    }
    if (art.rig === "plant") {
      poly([[-18,-18],[-13,-2],[13,-2],[18,-18]],"#be7148");box(-20,-23,40,7,"#e39562");
      const bend=p.attack ? p.swing*12 : Math.sin((f.frame||0)*0.1)*3;
      ctx.strokeStyle=body;ctx.lineWidth=8;ctx.beginPath();ctx.moveTo(0,-22);ctx.quadraticCurveTo(bend,-38,bend,-49);ctx.stroke();
      ellipse(bend,-49,20,16,accent);ellipse(bend+10,-47,12,10,"#f4eee1");
      poly([[bend+1,-51],[bend+20,-48],[bend+3,-43]],"#3f2732");
      ellipse(bend-8,-55,4,4,"#f4eee1");ellipse(bend-13,-45,3,3,"#f4eee1");
      poly([[0,-30],[-20,-39],[-13,-25]],body);poly([[0,-32],[20,-38],[13,-26]],body);
      ctx.restore();return;
    }
    if (art.rig === "robot") {
      box(-23,-8,46,8,accent);box(-8,-35,16,28,body);box(-20,-57,40,19,body);
      box(-15,-53,30,10,"#252b38");ellipse(-8,-48,5,4,"#e45449");ellipse(8,-48,5,4,"#e45449");
      limb(-18,-34,-p.arm,body);limb(18,-34,p.arm,body);
      ctx.restore();return;
    }
    if (has("cape") || has("robe") || has("coat")) poly([[-9,-39],[-22,-5],[13,-6],[8,-37]],has("coat")?body:accent);
    if(name === "Sephiroth") {poly([[-8,-40],[-15,-62],[-39,-54],[-51,-28],[-24,-34],[-18,-14]],"#191b27");for(let i=0;i<5;i++)poly([[-23-i*4,-42+i*3],[-45-i*2,-22+i*6],[-28-i*3,-27+i*5]],"#242633");}
    if ((has("wings") || has("wing")) && name !== "Sephiroth") {
      poly([[-6,-30],[-37,-52],[-27,-17],[-9,-11]], has("dinosaur") ? accent : "#e6e7ef");
      if (has("wings")) poly([[6,-30],[29,-47],[25,-18],[10,-11]], has("dinosaur") ? accent : "#e6e7ef");
    }
    if (has("shell")) ellipse(-10,-23,17,20,accent);
    if (has("backpack")) box(-19,-32,12,23,name === "Banjo & Kazooie" ? "#315aac" : accent);
    if (name === "Banjo & Kazooie") {ellipse(-17,-43,7,10,"#d94735");poly([[-20,-47],[-32,-43],[-20,-40]],"#efc956");}
    if (has("bear")) {ellipse(-9,-53,5,5,body);ellipse(10,-53,5,5,body);}
    if (has("tail")) poly([[-6,-9],[-29,-17],[-32,-34],[-24,-26],[-18,-17]],accent);
    if (has("lightning")) poly([[-8,-11],[-23,-19],[-17,-26],[-30,-36],[-38,-29],[-24,-22],[-30,-15],[-12,-5]],accent);
    if (has("spines") || has("spikes")) for (let i=0;i<3;i++) poly([[-10,-36+i*10],[-28,-29+i*10],[-10,-22+i*10]],body);
    if (has("flame")) poly([[-26,-12],[-34,-30],[-27,-25],[-24,-40],[-18,-23],[-17,-13]],"#ffac35");
    const round = has("round") || has("pac") || has("mouse") || has("turtle");
    ellipse(-8 + p.stride / 2,-3,round ? 10 : 7,5,round ? accent : boots);
    ellipse(9 - p.stride / 2,-3,round ? 10 : 7,5,round ? accent : boots);
    if (!round) for (const side of [-1,1]) {
      ctx.save();ctx.translate(side*6,-18);ctx.rotate(side*p.stride/18);
      box(-4,0,8,9,art.pants);
      ctx.translate(0,8);ctx.rotate(Math.abs(p.stride)/22);
      box(-3.5,0,7,9,art.pants);ctx.restore();
    }
    if (has("dress")) poly([[-7,-34],[-21,-4],[22,-4],[8,-34]],body);
    else if (has("block")) box(-11,-35,22,22,body);
    else if (art.rig === "human") poly([[-11,-38],[11,-38],[9,-17],[-9,-17]],body);
    else ellipse(0,-24,has("ape") ? 19 : round ? 21 : 13,round ? 21 : 17,body);
    if (has("belly") || has("dinosaur") || has("turtle")) ellipse(5,-21,10,13,"#eee2b1");
    if (has("overalls")) { box(-10,-28,20,15,accent); box(-9,-36,5,18,accent); box(5,-36,5,18,accent); ellipse(-6,-24,2,2,"#f8d14c"); ellipse(7,-24,2,2,"#f8d14c"); }
    if (has("stripes")) { box(-11,-31,22,4,accent); box(-11,-23,22,4,accent); }
    if (has("jacket") || has("gi") || has("coat")) poly([[-10,-37],[1,-20],[10,-37],[9,-14],[-9,-14]],body);
    if (has("tie")) poly([[1,-34],[6,-31],[7,-15],[1,-11],[-3,-17]],accent);
    if (has("clown")) {ellipse(0,-13,25,16,"#eeeeda");ellipse(0,-26,25,4,accent);ellipse(-8,-14,4,5,"#292e36");ellipse(8,-14,4,5,"#292e36");ellipse(0,-5,8,3,"#e54c48");ellipse(-20,-2,7,4,accent);ellipse(20,-2,7,4,accent);}
    if (has("robot")) { box(-17,-32,34,13,body); box(-6,-20,12,14,accent); box(-22,-5,44,7,body); }
    if (has("pot")) { poly([[-16,-17],[-12,-2],[12,-2],[16,-17]],"#bd6b42"); box(-18,-20,36,6,"#df8351"); box(-3,-40,6,20,body); }
    if (has("quadruped")) ellipse(-10,-18,22,11,body);
    if (has("plant")) { poly([[-12,-30],[-30,-47],[-3,-39],[14,-53],[20,-30]],"#4b9b57"); ellipse(0,-40,12,12,accent); }
    limb(-12,-33,-p.arm,body,has("gloves"));
    ctx.save(); ctx.translate(12,-33); ctx.rotate(p.arm);
    limb(0,0,-0.3,body,has("gloves") || has("boxer"));
    if (has("sword") || has("buster") || has("key")) {
      const length = name === "Sephiroth" ? 65 : has("buster") ? 48 : 32;
      const blade = name === "Pyra" ? "#ef554c" : name === "Mythra" ? "#f3dc84" : "#c9d5df";
      poly([[1,10],[has("buster") ? 13 : 5,10],[5,-length],[0,-length-5]],blade);
      box(-5,9,19,4,accent);
      if (has("ring")) {box(0,-length,7,length+10,"#d94449");ellipse(4,-12,7,7,"#e75258");ellipse(4,-12,3,3,"#58cde2");}
      if (has("key")) box(5,-length,12,7,"#efcc62");
    }
    if (has("hammer")) { box(0,-18,5,34,"#aa7541"); box(-10,-30,26,18,accent); }
    if (has("cannon") || has("blaster")) box(-3,5,has("cannon") ? 24 : 18,has("cannon") ? 12 : 7,accent);
    if (has("shield")) ellipse(-27,2,9,15,"#4066a0");
    if (has("staff")) { box(0,-50,4,65,"#dbbd55"); ellipse(2,-50,7,9,"#65d8d6"); }
    if (has("bow")) { ctx.beginPath(); ctx.arc(5,0,22,-1.4,1.4); ctx.strokeStyle=accent; ctx.lineWidth=4; ctx.stroke(); }
    if (has("whip")) {ctx.strokeStyle="#b7bac1";ctx.lineWidth=2;ctx.beginPath();ctx.moveTo(3,10);ctx.quadraticCurveTo(35,5,45,26);ctx.stroke();}
    if (has("coils")) {for(let i=0;i<8;i++)ellipse(7+i*4,11+Math.sin(i)*2,4,3,"#d4b554");ellipse(41,12,9,7,"#de7440");}
    if (has("pickaxe")) { box(0,-17,4,32,accent); box(-12,-20,27,6,"#a6d8da"); }
    if (has("book")) box(-6,8,13,17,accent);
    ctx.restore();
    if (!round || has("mouse")) {
      if (has("block")) box(-12,-57,24,23,skin);
      else ellipse(1,-46,art.rig === "human" ? 9 : 12,art.rig === "human" ? 10 : 13,has("animal") || has("dinosaur") || has("mouse") || has("bird") ? body : skin);
    }
    if (has("snout") || has("dinosaur") || has("ape") || has("frog") || has("bear")) ellipse(12,-39,12,8,has("ape") || has("bear") ? skin : body);
    if (has("bird")) poly([[8,-44],[23,-39],[8,-34]],"#efc357");
    if (has("ears")) {
      poly([[-11,-44],[-18,has("mouse") ? -76 : -64],[-3,-53]],body);
      poly([[6,-52],[15,has("mouse") ? -76 : -64],[17,-44]],accent);
    }
    if (["Marth","Lucina","Ike","Chrom","Roy","Link","Young Link","Toon Link","Cloud","Sephiroth","Byleth","Hero","Sora"].includes(name)) {
      const hair = art.hair;
      ellipse(-2,-54,13,6,hair);poly([[-13,-54],[-15,-36],[-8,-40],[-5,-53],[3,-44],[8,-52],[13,-45],[11,-57]],hair);
      if(["Lucina","Sephiroth","Byleth","Hero"].includes(name)) box(-15,-52,8,name === "Sephiroth"?42:28,hair);
    } else if (has("hair")) {
      if (has("spiky")) poly([[-12,-45],[-17,-59],[-5,-55],[-3,-69],[5,-57],[16,-65],[13,-50],[22,-51],[10,-40]],art.hair);
      else { ellipse(0,-53,13,7,art.hair); if(has("dress") || has("tall") || has("coat")) box(-15,-52,8,29,art.hair); }
    }
    if (has("tentacles")) { ellipse(0,-53,16,8,accent); box(-18,-53,7,31,accent); box(11,-53,7,28,accent); }
    if (has("ponytail")) poly([[-8,-55],[-22,-57],[-19,-27],[-11,-37]],art.hair);
    if (has("hood") || has("helmet") || (has("armor") && has("visor"))) { ellipse(0,-44,15,15,body); ellipse(4,-43,10,9,has("visor") ? "#7bdfbb" : skin); }
    if (has("cap")) {
      ellipse(0,round ? -42 : -55,14,7,has("overalls") ? body : accent);
      box(-5,round ? -44 : -55,24,4,has("overalls") ? body : accent);
      if (has("overalls")) {
        ellipse(5,-57,5,5,"#f3f0e5"); ctx.fillStyle=body; ctx.font="bold 7px sans-serif";
        ctx.fillText(name === "Luigi" ? "L" : name === "Wario" ? "W" : "M",2,-54);
      }
    }
    if (has("crown")) poly([[-11,-55],[-13,-65],[-5,-61],[0,-70],[5,-61],[13,-65],[11,-55]],"#f3cd55");
    if (has("horns") && name !== "Corrin") { poly([[-11,-51],[-16,-66],[-4,-54]],"#ece4d5"); poly([[8,-54],[15,-65],[14,-49]],"#ece4d5"); }
    if (has("tuft")) ellipse(0,round ? -48 : -61,5,8,accent);
    if (has("antenna")) { box(-1,-71,2,16,accent); ellipse(0,-73,4,4,accent); }
    if (has("headband") || has("scarf")) { box(-12,-49,25,4,accent); poly([[-10,-47],[-25,-42],[-23,-34],[-8,-43]],accent); }
    if (has("mask") || has("goggles")) box(-9,round ? -30 : -47,22,8,has("mask") ? accent : "#303546");
    if(has("glasses")) {ctx.strokeStyle="#25222e";ctx.lineWidth=1;ctx.strokeRect(-5,-49,8,5);ctx.strokeRect(5,-49,8,5);box(3,-48,2,1,"#25222e");}
    const eyeY = round && !has("mouse") ? -28 : -45;
    if (name === "Kirby") {
      ellipse(6,eyeY,3.4,7,"#24346d"); ellipse(-4,eyeY,3.4,7,"#24346d");
      ellipse(6,eyeY-3,1.6,2.5,"#ffffff"); ellipse(-4,eyeY-3,1.6,2.5,"#ffffff");
      ellipse(-12,-20,4,2,"#ed719e"); ellipse(13,-20,4,2,"#ed719e");
      ellipse(2,-16,2.4,1.8,"#963655");
    } else {
      ellipse(5,eyeY,2.2,4,"#182333");
      if (round) ellipse(-4,eyeY,2.2,4,"#182333");
    }
    if (has("cheeks")) { ellipse(-9,-35,4,3,"#e84d44"); ellipse(14,-35,4,3,"#e84d44"); }
    if (has("moustache") || has("beard")) { ellipse(3,-40,7,2.5,"#533b2f"); ellipse(10,-42,4,4,skin); }
    if (has("doctor")) ellipse(0,-58,5,5,"#a5c6d4");
    if (has("jewel") || has("flower") || has("stars") || has("pocket")) ellipse(2,-24,4,4,accent);
    if(has("dress")) {poly([[-6,-33],[6,-33],[17,-5],[-17,-5]],name === "Zelda"?"#f4eddb":body);box(-8,-31,16,3,"#d9bc55");}
    if(["Peach","Daisy","Zelda","Palutena","Rosalina & Luma"].includes(name)) {ellipse(8,-47,2,3,"#2a799e");ellipse(11,-42,2,2,"#dd8d85");}
    if(["Marth","Lucina","Roy","Chrom","Ike","Link","Young Link","Toon Link","Hero","Byleth","Pyra","Mythra","Corrin"].includes(name)) {
      box(-10,-36,20,3,"#d5bc69");box(-10,-19,20,3,"#73513d");ellipse(0,-18,2,2,"#e4c573");
      if(has("armor")) {ellipse(-12,-35,5,4,body);ellipse(12,-35,5,4,body);box(-8,-32,16,9,"#c7cbd1");}
    }
    if(name === "Link") {poly([[-10,-36],[8,-20],[9,-24],[-7,-38]],"#775438");box(-5,-29,10,2,"#f1edda");}
    if(name === "Ness" || name === "Lucas") {box(-11,-32,22,4,accent);box(-11,-24,22,4,accent);}
    if(name === "Villager") {ctx.fillStyle="#f5eee1";ctx.font="bold 11px sans-serif";ctx.fillText("1",-3,-23);}
    if(name === "Sheik") {box(-9,-45,20,6,"#e8dfc9");poly([[-6,-33],[0,-28],[6,-33],[0,-20]],"#c44149");box(-10,-17,20,3,"#b8b5ae");}
    if(name === "Joker") {poly([[-9,-49],[2,-51],[11,-47],[7,-43],[0,-45],[-5,-42]],"#f2f0e8");box(-12,-31,4,21,"#303140");box(7,-31,4,21,"#303140");}
    if(name === "Captain Falcon") {poly([[0,-51],[7,-47],[12,-50],[8,-42],[2,-43]],"#f0c951");box(-12,-17,24,3,"#c5873a");}
    if(name === "Little Mac") {box(-11,-19,22,5,"#f2f0df");box(-7,-17,14,4,accent);}
    if(name === "Ryu" || name === "Ken") {box(-12,-17,24,3,"#2e2c32");poly([[-9,-37],[1,-25],[8,-37],[4,-33],[1,-29],[-5,-33]],skin);}
    if(name === "Kazuya") {poly([[-10,-38],[10,-38],[8,-19],[-8,-19]],skin);box(-11,-17,22,3,"#ad343b");box(6,-13,3,9,"#ad343b");}
    if(name === "Terry") {poly([[-9,-36],[9,-36],[7,-18],[-7,-18]],"#f1eee4");box(-12,-35,5,19,body);box(8,-35,5,19,body);}
    if(name === "Bayonetta") {ctx.strokeStyle="#d7d5db";ctx.lineWidth=1;ctx.beginPath();ctx.moveTo(-8,-31);ctx.lineTo(7,-20);ctx.lineTo(-7,-16);ctx.stroke();}
    if(name === "Inkling") {box(-10,-25,20,6,"#282c33");ellipse(7,-46,4,6,"#eceee5");ellipse(8,-46,2,4,"#212b34");}
    if (name === "Min Min") {box(-9,-47,21,5,"#d78d35");ellipse(6,-49,4,3,"#f0d884");box(-12,-30,24,4,"#e8c264");ellipse(-2,-60,16,5,"#da783d");poly([[-17,-60],[-9,-70],[10,-70],[15,-59]],body);}
    if(has("hood")) {ellipse(0,-47,14,15,"#eee4d1");ellipse(3,-47,9,10,skin);box(-12,-22,24,4,"#eee4d1");}
    if(name === "Olimar") {ctx.strokeStyle="rgba(200,232,247,0.8)";ctx.lineWidth=1.5;ctx.beginPath();ctx.ellipse(0,-47,19,22,0,0,Math.PI*2);ctx.stroke();ellipse(0,-73,3,3,"#eb593f");}
    if(name === "Sora") {box(-10,-30,20,3,"#f4eed6");ellipse(-9,-2,9,5,"#f2ce51");ellipse(10,-2,9,5,"#f2ce51");}
    if(name === "Pyra" || name === "Mythra") {ellipse(0,-29,3,4,"#68e4c6");box(-10,-21,20,2,"#cfb358");}
    if (has("star")) {poly([[27,-37],[30,-44],[33,-37],[40,-36],[35,-31],[36,-24],[30,-28],[24,-24],[25,-31],[20,-36]],accent);ellipse(28,-34,1,2,"#27323d");ellipse(33,-34,1,2,"#27323d");}
    if (has("pac")) poly([[5,-26],[23,-36],[23,-16]],"#202534");
    ctx.restore();
  }
  function drawStage(ctx, info, backdrop, x, y) {
    const palettes = {jungle:["#142b36", "#568363", "#b6b97a"], sea:["#263c68", "#75aeb9", "#ded4a1"],
      dream:["#524783", "#d69ec7", "#c1e3bc"], castle:["#35465b", "#a6b4bd", "#c8ad83"],
      city:["#323b65", "#af8b85", "#a4c5b2"], stadium:["#10243c", "#346c82", "#8fccbd"],
      battle:["#283853", "#887b9c", "#c5b5ae"], training:["#233545", "#536d80", "#a5c4d4"],
      space:["#111a33", "#484469", "#b0a6ca"]};
    const [sky, horizon, ground] = palettes[info.theme] || palettes.space;
    const gradient = ctx.createLinearGradient(0, 0, 0, viewport.height);
    gradient.addColorStop(0, sky); gradient.addColorStop(1, horizon);
    ctx.fillStyle = gradient; ctx.fillRect(0,0,800,viewport.height);
    // Stage-select icons contain their own camera and foreground; never enlarge them as scenery.
    if (backdrop) {
      const scale=Math.min(1.5,108/backdrop.naturalWidth,90/backdrop.naturalHeight);
      ctx.save();ctx.globalAlpha=0.8;ctx.drawImage(backdrop,672,32,backdrop.naturalWidth*scale,backdrop.naturalHeight*scale);ctx.restore();
    }
    if (info.theme === "training") {
      ctx.strokeStyle="rgba(210,235,255,0.12)"; ctx.lineWidth=1;
      for(let i=-240;i<=240;i+=20) {ctx.beginPath();ctx.moveTo(x(i),35);ctx.lineTo(x(i),330);ctx.stroke();}
      for(let i=-40;i<=140;i+=20) {ctx.beginPath();ctx.moveTo(20,y(i));ctx.lineTo(780,y(i));ctx.stroke();}
    } else {
      for(let i=0;i<9;i++) {
        const px=x((i-4)*45), base=y(-25), peak=y(45+(i%3)*14);
        ctx.fillStyle = i%2 ? "rgba(10,25,45,0.24)" : "rgba(200,225,220,0.08)";
        ctx.beginPath();ctx.moveTo(px-90,base);ctx.lineTo(px,peak);ctx.lineTo(px+110,base);ctx.fill();
        if(info.theme === "jungle") {
          ctx.fillStyle="#274737";ctx.fillRect(px-6,peak,12,base-peak);
          ctx.beginPath();ctx.ellipse(px,peak,55,25,0,0,Math.PI*2);ctx.fill();
        }
      }
      if(info.theme === "sea") {ctx.fillStyle="rgba(82,173,204,0.5)";ctx.fillRect(0,y(-30),800,viewport.height-y(-30));}
      if(info.theme === "stadium") {ctx.strokeStyle="#82c4cf";ctx.lineWidth=2;ctx.strokeRect(200,75,400,90);}
    }
    // Only known competitive forms get illustrative platforms; other layouts stay unknown.
    const battle = info.form === "battlefield" || /Battlefield/.test(info.name);
    const flat = info.form === "omega" || info.name === "Final Destination" || battle;
    if (flat || info.theme === "training") {
      const half = info.name === "Big Battlefield" ? 110 : 85;
      const scale=Math.abs(x(1)-x(0));
      const floor = y(0), left = info.theme === "training" ? 20 : x(-half), right = info.theme === "training" ? 780 : x(half);
      ctx.fillStyle=ground;ctx.beginPath();ctx.moveTo(left,floor);ctx.lineTo(right,floor);
      ctx.lineTo(right-6*scale,floor+8*scale);ctx.lineTo(left+6*scale,floor+8*scale);ctx.closePath();ctx.fill();
      ctx.strokeStyle="#eef3de";ctx.lineWidth=Math.max(1,scale);ctx.beginPath();ctx.moveTo(left,floor);ctx.lineTo(right,floor);ctx.stroke();
      const platforms = info.name === "Small Battlefield" ? [[-58,-22,27],[22,58,27]] :
        info.name === "Big Battlefield" ? [[-78,-42,27],[42,78,27],[-52,-16,54],[16,52,54],[-18,18,81]] :
        [[-58,-22,27],[22,58,27],[-18,18,54]];
      if (battle) for(const [a,b,h] of platforms) {
        ctx.strokeStyle=ground;ctx.lineWidth=2*scale;ctx.beginPath();ctx.moveTo(x(a),y(h));ctx.lineTo(x(b),y(h));ctx.stroke();
      }
    }
    const shade=ctx.createLinearGradient(0,0,0,viewport.height);shade.addColorStop(0,"rgba(0,0,0,0.25)");shade.addColorStop(0.6,"transparent");shade.addColorStop(1,"rgba(0,0,0,0.55)");
    ctx.fillStyle=shade;ctx.fillRect(0,0,800,viewport.height);
  }
  function drawImageCover(ctx, image, width, height) {
    const scale = Math.max(width / image.naturalWidth, height / image.naturalHeight);
    ctx.drawImage(image, (width-image.naturalWidth*scale)/2, (height-image.naturalHeight*scale)/2,
      image.naturalWidth*scale, image.naturalHeight*scale);
  }
  return {profiles, profile, pose, drawFighter, drawImageCover, drawStage, stageInfo, camera, interpolateFighter, appearance, fighterMetrics, viewport};
})();
if (typeof module !== "undefined") module.exports = BattleCanvas;
