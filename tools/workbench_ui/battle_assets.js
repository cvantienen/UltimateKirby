"use strict";
const BattleAssets = (() => {
  const definitions = new Map(), appearances = new Map();
  const aliases = new Map([[111,36],[112,37],[113,38],[114,43],[115,90],[116,91]]);
  const fallback = {name:"Unknown fighter",body:"#869bad",accent:"#d9e1ea",traits:["helmet"],rig:"human",height:22,width:1,colors:{},animation:{cadence:0.5}};
  const profiles = [];
  function register(definition) {
    if (!definition || !Number.isInteger(definition.kind) || definition.kind < 0 ||
        typeof definition.name !== "string" || !Array.isArray(definition.traits) ||
        !definition.traits.every(trait => typeof trait === "string") ||
        !Number.isFinite(definition.height) || definition.height <= 0 || definition.height > 100 ||
        !Number.isFinite(definition.width) || definition.width <= 0 || definition.width > 3 ||
        !/^#[0-9a-f]{6}$/i.test(definition.body) || !/^#[0-9a-f]{6}$/i.test(definition.accent))
      throw new Error("Invalid fighter asset definition");
    const colors = Object.fromEntries(Object.entries(definition.colors || {}).filter(([,value]) => /^#[0-9a-f]{6}$/i.test(value)));
    const cadence = definition.animation?.cadence;
    const defaults = {head:1,shoulders:1,legs:1,hands:1,shoes:1,stance:0,lean:0};
    const model = Object.fromEntries(Object.entries(defaults).map(([key,value]) => {
      const input = definition.model?.[key];
      return [key,Number.isFinite(input) && (key === 'stance' || key === 'lean' ? Math.abs(input) <= 2 : input >= 0.5 && input <= 2) ? input : value];
    }));
    const asset = {...definition,colors,model,animation:{cadence:Number.isFinite(cadence) && cadence > 0 && cadence <= 2 ? cadence : 0.5}};
    definitions.set(asset.kind,asset); appearances.delete(asset.kind);
    profiles[asset.kind] = [asset.name,asset.body,asset.accent,asset.traits.join(" ")];
  }
  function canonical(kind) { return aliases.get(kind) ?? kind; }
  function profile(kind) { return profiles[canonical(kind)] || [fallback.name,fallback.body,fallback.accent,fallback.traits.join(" ")]; }
  function appearance(kind) {
    const key = canonical(kind);
    if (!appearances.has(key)) {
      const art = definitions.get(key) || {...fallback,model:{head:1,shoulders:1,legs:1,hands:1,shoes:1,stance:0,lean:0}}, colors = art.colors;
      appearances.set(key,{...art,traits:new Set(art.traits),hair:colors.hair || art.accent,
        skin:colors.skin || "#f2cca4",pants:colors.pants || art.body,gloves:colors.gloves,
        boots:colors.boots || "#493d3c",muzzle:colors.muzzle || art.body});
    }
    return appearances.get(key);
  }
  function fighterMetrics(fighter) {
    const art = appearance(fighter.kind);
    const scale = Number.isFinite(fighter.battle?.scale) && fighter.battle.scale > 0 ? Math.min(3,fighter.battle.scale) : 1;
    return {...art,height:art.height*scale};
  }
  if (typeof module !== "undefined") {
    const manifest = require("./battle_assets/manifest.json");
    const catalog = require("./battle_assets/fighters.json");
    const fs = require("node:fs");
    for (const {path} of manifest.fighters) {
      const override = "./battle_assets/" + path;
      register(fs.existsSync(__dirname + "/" + override) ? require(override) : catalog[path]);
    }
  }
  return {register,profile,profiles,appearance,fighterMetrics,canonical};
})();
if (typeof module !== "undefined") module.exports = BattleAssets;
