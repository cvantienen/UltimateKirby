"use strict";
const BattleCanvas = (() => {
  const local = typeof module !== "undefined";
  const assets = local ? require("./battle_assets.js") : BattleAssets;
  const animation = local ? require("./battle_animation.js") : BattleAnimation;
  const fighters = local ? require("./battle_fighters.js") : BattleFighters;
  const stages = local ? require("./battle_stages.js") : BattleStages;
  return {...assets,...animation,...fighters,...stages};
})();
if (typeof module !== "undefined") module.exports = BattleCanvas;
