"use strict";
// Profiles describe original geometric caricatures, not extracted game sprites.
const BattleCanvas = (() => {
  const profiles = [
    ["Mario", "#e53032", "#245ccd", "cap moustache overalls"],
    ["Donkey Kong", "#865332", "#d93632", "ape tie"],
    ["Link", "#43a768", "#eac36b", "cap sword shield"],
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
    ["Mewtwo", "#d4cee5", "#9660ba", "animal tail horns tall"],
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
    ["Banjo & Kazooie", "#ad773e", "#eec841", "animal backpack bird bulky"],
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
  function pose(f, frame) {
    const state = f.status_name || "";
    const speed = Number.isFinite(f.vx) ? Math.abs(f.vx) : 0;
    const stopped = f.stopped === true || f.damage_stop === true;
    const motionFrame = Number.isFinite(f.frame) ? f.frame : frame;
    const phase = stopped ? 0 : Math.sin(motionFrame * 0.55);
    const run = /run|dash|walk/i.test(state);
    const air = /jump|fall|fly/i.test(state) || f.situation === 1;
    const guard = /guard|shield/i.test(state);
    const hit = /damage|hitstun/i.test(state) || (Number.isFinite(f.reaction) && f.reaction > 0);
    const attack = /attack|special|catch|throw/i.test(state) || f.battle?.active_attacks > 0;
    const stride = run ? phase * Math.min(9, 3 + speed * 2) : air ? 5 : 0;
    return {stride, arm: attack ? -1.1 : guard ? -0.7 : -stride / 14,
      lean: hit ? -0.35 : run ? Math.min(0.28, speed * 0.05) : 0,
      sx: guard ? 1.1 : air ? 0.94 : 1 + Math.abs(stride) * 0.004,
      sy: guard ? 0.84 : air ? 1.03 + Math.min(0.12, Math.abs(Number.isFinite(f.vy) ? f.vy : 0) * 0.02) : 1 - Math.abs(stride) * 0.004,
      bob: run ? -Math.abs(phase) * 3 : 0};
  }
  function drawFighter(ctx, f, x, y, frame) {
    const [name, body, accent, features] = profile(f.kind);
    const has = (trait) => features.split(" ").includes(trait);
    const p = pose(f, frame);
    const skin = has("pale") ? "#ebeeec" : "#f2cca4";
    const outline = "#202534";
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
      ctx.save(); ctx.translate(x, y); ctx.rotate(angle); box(-4, 0, 8, 15, color);
      ellipse(0, 16, glove ? 6 : 4, 5, glove ? "#f3f0e5" : skin); ctx.restore();
    }
    ctx.save(); ctx.translate(x, y + p.bob);
    ctx.scale((Number.isFinite(f.facing) && f.facing < 0 ? -1 : 1) * p.sx, p.sy);
    ctx.rotate(p.lean);
    const size = has("small") ? 0.82 : has("bulky") ? 1.17 : 1;
    const nativeScale = Number.isFinite(f.battle?.scale) && f.battle.scale > 0 ? Math.min(3, f.battle.scale) : 1;
    ctx.scale(size * nativeScale, (has("tall") ? 1.15 : size) * nativeScale);
    if (has("cape") || has("robe") || has("coat")) poly([[-9,-39],[-22,-5],[13,-6],[8,-37]], accent);
    if (has("wings") || has("wing")) {
      poly([[-6,-30],[-37,-52],[-27,-17],[-9,-11]], has("dinosaur") ? accent : "#e6e7ef");
      if (has("wings")) poly([[6,-30],[29,-47],[25,-18],[10,-11]], has("dinosaur") ? accent : "#e6e7ef");
    }
    if (has("shell")) ellipse(-10,-23,17,20,accent);
    if (has("backpack")) box(-19,-32,12,23,accent);
    if (has("tail")) poly([[-6,-9],[-29,-17],[-32,-34],[-24,-26],[-18,-17]],accent);
    if (has("lightning")) poly([[-8,-11],[-23,-19],[-17,-26],[-30,-36],[-38,-29],[-24,-22],[-30,-15],[-12,-5]],accent);
    if (has("spines") || has("spikes")) for (let i=0;i<3;i++) poly([[-10,-36+i*10],[-28,-29+i*10],[-10,-22+i*10]],body);
    if (has("flame")) poly([[-26,-12],[-34,-30],[-27,-25],[-24,-40],[-18,-23],[-17,-13]],"#ffac35");
    const round = has("round") || has("pac") || has("mouse") || has("turtle");
    ellipse(-8 + p.stride / 2,-3,round ? 10 : 7,5,round ? accent : "#493d3c");
    ellipse(9 - p.stride / 2,-3,round ? 10 : 7,5,round ? accent : "#493d3c");
    if (!round) { box(-10 + p.stride / 2,-18,8,15,has("overalls") ? accent : body); box(3-p.stride/2,-18,8,15,has("overalls") ? accent : body); }
    if (has("dress")) poly([[-7,-34],[-21,-4],[22,-4],[8,-34]],body);
    else if (has("block")) box(-11,-35,22,22,body);
    else ellipse(0,-24,has("ape") ? 19 : round ? 21 : 13,round ? 21 : 17,body);
    if (has("belly") || has("dinosaur") || has("turtle")) ellipse(5,-21,10,13,"#eee2b1");
    if (has("overalls")) { box(-10,-28,20,15,accent); box(-9,-36,5,18,accent); box(5,-36,5,18,accent); ellipse(-6,-24,2,2,"#f8d14c"); ellipse(7,-24,2,2,"#f8d14c"); }
    if (has("stripes")) { box(-11,-31,22,4,accent); box(-11,-23,22,4,accent); }
    if (has("jacket") || has("gi") || has("coat")) poly([[-10,-37],[1,-20],[10,-37],[9,-14],[-9,-14]],body);
    if (has("tie")) poly([[1,-34],[6,-31],[7,-15],[1,-11],[-3,-17]],accent);
    if (has("clown")) { ellipse(0,-9,24,12,"#eeeeda"); ellipse(10,-10,6,4,"#e54c48"); }
    if (has("robot")) { box(-17,-32,34,13,body); box(-6,-20,12,14,accent); box(-22,-5,44,7,body); }
    if (has("pot")) { poly([[-16,-17],[-12,-2],[12,-2],[16,-17]],"#bd6b42"); box(-18,-20,36,6,"#df8351"); box(-3,-40,6,20,body); }
    if (has("quadruped")) ellipse(-10,-18,22,11,body);
    if (has("plant")) { poly([[-12,-30],[-30,-47],[-3,-39],[14,-53],[20,-30]],"#4b9b57"); ellipse(0,-40,12,12,accent); }
    limb(-12,-33,-p.arm,body,has("gloves"));
    ctx.save(); ctx.translate(12,-33); ctx.rotate(p.arm);
    limb(0,0,-0.3,body,has("gloves") || has("boxer"));
    if (has("sword") || has("buster") || has("key")) {
      const length = name === "Sephiroth" ? 65 : has("buster") ? 48 : 32;
      poly([[1,10],[has("buster") ? 13 : 5,10],[5,-length],[0,-length-5]],"#c9d5df");
      box(-5,9,19,4,accent);
      if (has("ring")) ellipse(4,-12,7,7,"#e75258");
      if (has("key")) box(5,-length,12,7,"#efcc62");
    }
    if (has("hammer")) { box(0,-18,5,34,"#aa7541"); box(-10,-30,26,18,accent); }
    if (has("cannon") || has("blaster")) box(-3,5,has("cannon") ? 24 : 18,has("cannon") ? 12 : 7,accent);
    if (has("shield")) ellipse(-27,2,9,15,"#4066a0");
    if (has("staff")) { box(0,-50,4,65,"#dbbd55"); ellipse(2,-50,7,9,"#65d8d6"); }
    if (has("bow")) { ctx.beginPath(); ctx.arc(5,0,22,-1.4,1.4); ctx.strokeStyle=accent; ctx.lineWidth=4; ctx.stroke(); }
    if (has("whip") || has("coils")) for(let i=0;i<6;i++) ellipse(7+i*6,11+Math.sin(i)*3,4,3,accent);
    if (has("pickaxe")) { box(0,-17,4,32,accent); box(-12,-20,27,6,"#a6d8da"); }
    if (has("book")) box(-6,8,13,17,accent);
    ctx.restore();
    if (!round || has("mouse")) {
      if (has("block")) box(-12,-57,24,23,skin);
      else ellipse(1,-43,has("ape") ? 16 : 12,13,has("animal") || has("dinosaur") || has("mouse") || has("bird") ? body : skin);
    }
    if (has("snout") || has("dinosaur") || has("ape") || has("frog")) ellipse(12,-39,12,8,has("ape") ? skin : body);
    if (has("bird")) poly([[8,-44],[23,-39],[8,-34]],"#efc357");
    if (has("ears")) {
      poly([[-11,-44],[-18,has("mouse") ? -76 : -64],[-3,-53]],body);
      poly([[6,-52],[15,has("mouse") ? -76 : -64],[17,-44]],accent);
    }
    if (has("hair")) {
      if (has("spiky")) poly([[-12,-45],[-17,-59],[-5,-55],[-3,-69],[5,-57],[16,-65],[13,-50],[22,-51],[10,-40]],accent);
      else { ellipse(0,-53,13,7,accent); if(has("dress") || has("tall") || has("coat")) box(-15,-52,8,29,accent); }
    }
    if (has("tentacles")) { ellipse(0,-53,16,8,accent); box(-18,-53,7,31,accent); box(11,-53,7,28,accent); }
    if (has("ponytail")) poly([[-8,-55],[-22,-57],[-19,-27],[-11,-37]],accent);
    if (has("hood") || has("helmet") || has("armor")) { ellipse(0,-44,15,15,body); ellipse(4,-43,10,9,has("visor") ? "#7bdfbb" : skin); }
    if (has("cap")) {
      ellipse(0,round ? -42 : -55,14,7,has("overalls") ? body : accent);
      box(-5,round ? -44 : -55,24,4,has("overalls") ? body : accent);
      if (has("overalls")) {
        ellipse(5,-57,5,5,"#f3f0e5"); ctx.fillStyle=body; ctx.font="bold 7px sans-serif";
        ctx.fillText(name === "Luigi" ? "L" : name === "Wario" ? "W" : "M",2,-54);
      }
    }
    if (has("crown")) poly([[-11,-55],[-13,-65],[-5,-61],[0,-70],[5,-61],[13,-65],[11,-55]],"#f3cd55");
    if (has("horns")) { poly([[-11,-51],[-16,-66],[-4,-54]],"#ece4d5"); poly([[8,-54],[15,-65],[14,-49]],"#ece4d5"); }
    if (has("tuft")) ellipse(0,round ? -48 : -61,5,8,accent);
    if (has("antenna")) { box(-1,-71,2,16,accent); ellipse(0,-73,4,4,accent); }
    if (has("headband") || has("scarf")) { box(-12,-49,25,4,accent); poly([[-10,-47],[-25,-42],[-23,-34],[-8,-43]],accent); }
    if (has("mask") || has("goggles") || has("glasses")) box(-9,round ? -30 : -47,22,8,has("mask") ? accent : "#303546");
    const eyeY = round && !has("mouse") ? -28 : -45;
    ellipse(5,eyeY,2.2,4,"#182333");
    if (round) ellipse(-4,eyeY,2.2,4,"#182333");
    if (has("cheeks")) { ellipse(-9,-35,4,3,"#e84d44"); ellipse(14,-35,4,3,"#e84d44"); }
    if (has("moustache") || has("beard")) { ellipse(3,-37,8,3,"#533b2f"); ellipse(10,-39,5,5,skin); }
    if (has("doctor")) ellipse(0,-58,5,5,"#a5c6d4");
    if (has("jewel") || has("flower") || has("stars") || has("pocket")) ellipse(2,-24,4,4,accent);
    if (has("star")) poly([[27,-37],[30,-44],[33,-37],[40,-36],[35,-31],[36,-24],[30,-28],[24,-24],[25,-31],[20,-36]],accent);
    if (has("pac")) poly([[5,-26],[23,-36],[23,-16]],"#202534");
    ctx.restore();
  }
  function drawImageCover(ctx, image, width, height) {
    const scale = Math.max(width / image.naturalWidth, height / image.naturalHeight);
    ctx.drawImage(image, (width-image.naturalWidth*scale)/2, (height-image.naturalHeight*scale)/2,
      image.naturalWidth*scale, image.naturalHeight*scale);
  }
  return {profiles, profile, pose, drawFighter, drawImageCover};
})();
if (typeof module !== "undefined") module.exports = BattleCanvas;
