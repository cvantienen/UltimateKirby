"use strict";
const BattleCanvas = (() => {
  const local = typeof module !== "undefined";
  const assets = local ? require("./battle_assets.js") : BattleAssets;
  const animation = local ? require("./battle_animation.js") : BattleAnimation;
  const fighters = local ? require("./battle_fighters.js") : BattleFighters;
  const stages = local ? require("./battle_stages.js") : BattleStages;
  function worldShape(detail) {
    const values = detail.values;
    if (detail.availability !== "available" || !Number.isFinite(values?.radius) || values.radius <= 0 || detail.shape === "aabb") return null;
    const endpoints = detail.coordinate_space === "world" ? values : detail.world_endpoints;
    if (![endpoints?.start, endpoints?.end].every(p => Array.isArray(p) && p.length === 3 && p.every(Number.isFinite))) return null;
    return {start:endpoints.start, end:endpoints.end, radius:values.radius};
  }
  return {...assets,...animation,...fighters,...stages,worldShape};
})();
if (typeof module !== "undefined") module.exports = BattleCanvas;
