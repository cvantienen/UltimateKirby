"use strict";
const BattleStages = (() => {
  const viewport = {width:800, height:450};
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
  function camera(points, info = stageInfo(null)) {
    const valid = points.filter(p => Number.isFinite(p.x) && Number.isFinite(p.y));
    const wide = info.name === "Big Battlefield";
    const close = valid.length && !wide && info.form !== "unknown";
    const half = wide ? 115 : close ? 54 : 90;
    const xs = valid.map(p => p.x);
    const focus = valid.length ? (Math.min(...xs) + Math.max(...xs)) / 2 : 0;
    const anchor = close ? Math.max(-65, Math.min(65, focus * 0.8)) : 0;
    const left = Math.min(anchor-half, ...xs.map(x => x-18));
    const right = Math.max(anchor+half, ...xs.map(x => x+18));
    const bottom = Math.min(-16, ...valid.map(p => p.y-12));
    const top = Math.max(wide ? 105 : close ? 42 : 70, ...valid.map(p => p.y + (p.height || 24) + 12));
    return projection((left+right)/2, (top+bottom)/2, Math.min(close ? 5.5 : 3.7, 720/(right-left), 320/(top-bottom)));
  }
  function projection(centerX, centerY, scale) {
    return {scale, centerX, centerY, x: value => 400 + (value-centerX)*scale,
      y: value => 208 - (value-centerY)*scale};
  }
  function follow(previous, target, elapsed) {
    if (!previous || !(elapsed >= 0 && elapsed < 250000)) return target;
    const blend = 1 - Math.exp(-elapsed / 110000);
    const dx = (previous.centerX-target.centerX)*(1-blend);
    const dy = (previous.centerY-target.centerY)*(1-blend);
    // Fit the whole target immediately on zoom-out, even while the center catches up.
    const scale = Math.min(previous.scale+(target.scale-previous.scale)*blend,
      390/(360/target.scale+Math.abs(dx)), 172/(160/target.scale+Math.abs(dy)), target.scale);
    return projection(target.centerX+dx, target.centerY+dy, scale);
  }
  function drawStage(ctx, info, backdrop, x, y, decorative = true, seconds = 0) {
    const palettes = {jungle:["#142b36", "#568363", "#b6b97a"], sea:["#263c68", "#75aeb9", "#ded4a1"],
      dream:["#524783", "#d69ec7", "#c1e3bc"], castle:["#35465b", "#a6b4bd", "#c8ad83"],
      city:["#323b65", "#af8b85", "#a4c5b2"], stadium:["#10243c", "#346c82", "#8fccbd"],
      battle:["#283853", "#887b9c", "#c5b5ae"], training:["#233545", "#536d80", "#a5c4d4"],
      space:["#111a33", "#484469", "#b0a6ca"]};
    const [sky, horizon, ground] = palettes[info.theme] || palettes.space;
    const gradient = ctx.createLinearGradient(0, 0, 0, viewport.height);
    gradient.addColorStop(0, sky); gradient.addColorStop(1, horizon);
    ctx.fillStyle = gradient; ctx.fillRect(0,0,800,viewport.height);
    const hasBackdrop = decorative && backdrop && Number.isFinite(backdrop.naturalWidth) && backdrop.naturalWidth > 0 &&
      Number.isFinite(backdrop.naturalHeight) && backdrop.naturalHeight > 0;
    if (hasBackdrop) {
      ctx.save();
      ctx.beginPath();ctx.rect(0,0,viewport.width,viewport.height);ctx.clip();
      ctx.translate(-24 + 20*Math.tanh((x(0)-400)/350), -14 + 12*Math.tanh((y(0)-300)/180));
      drawImageCover(ctx,backdrop,viewport.width+48,viewport.height+28);
      ctx.fillStyle = "rgba(6,16,35,0.23)";
      ctx.fillRect(0,0,viewport.width+48,viewport.height+28);
      ctx.restore();
    }
    if (!decorative || (!hasBackdrop && (info.form === "unknown" || info.theme === "training"))) {
      ctx.fillStyle="#142135"; ctx.fillRect(0,0,viewport.width,viewport.height);
      ctx.strokeStyle="rgba(210,235,255,0.12)"; ctx.lineWidth=1;
      for(let i=-240;i<=240;i+=20) {ctx.beginPath();ctx.moveTo(x(i),35);ctx.lineTo(x(i),330);ctx.stroke();}
      for(let i=-40;i<=140;i+=20) {ctx.beginPath();ctx.moveTo(20,y(i));ctx.lineTo(780,y(i));ctx.stroke();}
    } else if (!hasBackdrop && info.name === "NorthernCave") {
      const glow = ctx.createRadialGradient(410, 240, 15, 410, 240, 440);
      glow.addColorStop(0, "#479b98"); glow.addColorStop(0.52, "#164356"); glow.addColorStop(1, "#0b1024");
      ctx.fillStyle = glow; ctx.fillRect(0, 0, 800, 450);
      for (let i = 0; i < 32; i++) {
        const u = i * 27, base = i % 2 ? 450 : 0;
        const height = (50 + Math.abs(u - 400) * 0.34 + (i * 37 % 65)) * (base ? -1 : 1);
        ctx.fillStyle = i % 3 ? "#101934cc" : "#15344cbb";
        ctx.beginPath(); ctx.moveTo(u - 65, base); ctx.lineTo(u + 12, base + height); ctx.lineTo(u + 34, base); ctx.fill();
      }
      ctx.fillStyle = "#9bffe7aa";
      for (let i = 0; i < 86; i++) {
        const v = 450 - (i * 83 + seconds * (7 + i % 6)) % 450;
        ctx.fillRect((i * 137) % 800 + 8 * Math.sin(seconds + i), v, 2, 2);
      }
    } else if (!hasBackdrop && info.theme === "space") {
      for (let i=0;i<115;i++) {
        const size = i%7 ? 1 : 2;
        ctx.fillStyle = i%3 ? "#bedafa88" : "#ffe4cdbb";
        ctx.fillRect((i*233)%800,(i*i*13+i*7)%450,size,size);
      }
      const planet = ctx.createLinearGradient(0,75,0,250);
      planet.addColorStop(0,"#c8ecff"); planet.addColorStop(0.08,"#759edf");
      planet.addColorStop(1,"#28234600");
      ctx.fillStyle=planet;
      ctx.beginPath();ctx.arc(608,165,90,0,Math.PI*2);ctx.fill();
    } else if (!hasBackdrop) {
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
    const battle = info.form === "battlefield" || (info.form === "normal" && /Battlefield/.test(info.name));
    const flat = info.form === "omega" || info.name === "Final Destination" || battle;
    if (flat || info.theme === "training") {
      const half = info.name === "Big Battlefield" ? 110 : 85;
      const scale=Math.abs(x(1)-x(0));
      const floor = y(0), left = info.theme === "training" ? 20 : x(-half), right = info.theme === "training" ? 780 : x(half);
      const light = info.theme === "space" ? "#ee9fff" : "#9ef4ff";
      function deck(l,r,top,depth) {
        const d = depth*scale, mid = (l+r)/2;
        function face(color,points) {
          ctx.beginPath();
          points.forEach(([u,v],i)=>i ? ctx.lineTo(u,v) : ctx.moveTo(u,v));
          ctx.closePath();ctx.fillStyle=color;ctx.fill();
        }
        const metal = ctx.createLinearGradient(0,top,0,top+d);
        metal.addColorStop(0,ground); metal.addColorStop(0.24,"#556582");
        metal.addColorStop(0.3,"#293453"); metal.addColorStop(1,"#101425");
        face(metal,[[l,top],[r,top],[r-d*0.65,top+d],[l+d*0.65,top+d]]);
        for (const edge of [l,r]) {
          const dir = edge===l ? 1 : -1;
          face("#364365",[[edge,top],[edge+dir*d*2,top+d*0.3],[edge+dir*d,top+d]]);
          face(light,[[edge,top],[edge+dir*d,top],[edge+dir*d*0.5,top+d*0.45]]);
        }
        const lip = Math.max(1,scale*0.52);
        ctx.fillStyle="#fff6da";ctx.fillRect(l,top,r-l,lip);
        ctx.fillStyle=light;ctx.fillRect(l+d,top+d*0.32,r-l-2*d,lip*0.55);
        face(light,[[mid-d*0.42,top+lip],[mid+d*0.42,top+lip],[mid,top+d*0.8]]);
      }
      if (info.theme !== "training") {
        const mid=(left+right)/2, span=right-left;
        ctx.fillStyle="#18213b";
        ctx.beginPath(); ctx.moveTo(left+scale*6,floor+scale*7);
        ctx.lineTo(mid-span*0.22,floor+scale*21);ctx.lineTo(mid,floor+scale*28);
        ctx.lineTo(mid+span*0.22,floor+scale*21);ctx.lineTo(right-scale*6,floor+scale*7);
        ctx.closePath();ctx.fill();
      }
      deck(left,right,floor,9);
      const platforms = info.name === "Small Battlefield" ? [[-58,-22,27],[22,58,27]] :
        info.name === "Big Battlefield" ? [[-78,-42,27],[42,78,27],[-52,-16,54],[16,52,54],[-18,18,81]] :
        [[-58,-22,27],[22,58,27],[-18,18,54]];
      if (battle) for(const [a,b,h] of platforms) {
        deck(x(a),x(b),y(h),3.5);
      }
    }
    if (decorative) {
      // A soft edge vignette separates labels and HUD from bright local artwork.
      const edges = ctx.createLinearGradient(0,0,800,0);
      edges.addColorStop(0,"#060f245c"); edges.addColorStop(0.2,"#060f2400");
      edges.addColorStop(0.8,"#060f2400"); edges.addColorStop(1,"#060f245c");
      ctx.fillStyle = edges; ctx.fillRect(0,0,800,450);
    }
    const shade=ctx.createLinearGradient(0,0,0,viewport.height);shade.addColorStop(0,"rgba(0,0,0,0.25)");shade.addColorStop(0.6,"transparent");shade.addColorStop(1,"rgba(0,0,0,0.55)");
    ctx.fillStyle=shade;ctx.fillRect(0,0,800,viewport.height);
  }
  function drawImageCover(ctx, image, width, height) {
    const scale = Math.max(width / image.naturalWidth, height / image.naturalHeight);
    ctx.drawImage(image, (width-image.naturalWidth*scale)/2, (height-image.naturalHeight*scale)/2,
      image.naturalWidth*scale, image.naturalHeight*scale);
  }
  return {viewport, stageInfo, camera, follow, drawStage, drawImageCover};
})();
if (typeof module !== "undefined") module.exports = BattleStages;
