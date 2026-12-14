"use strict";
const BattleAnimation = (() => {
  const assets = typeof module !== "undefined" ? require("./battle_assets.js") : BattleAssets;
  const appearance = assets.appearance;
  function interpolateFighter(before, after, amount) {
    amount = Number.isFinite(amount) ? Math.max(0,Math.min(1,amount)) : 0;
    const result = {...before, x: before.x + (after.x - before.x) * amount,
      y: before.y + (after.y - before.y) * amount};
    if (before.motion === after.motion && before.status === after.status &&
        !before.stopped && !before.damage_stop && Number.isFinite(before.frame) &&
        Number.isFinite(after.frame) && after.frame >= before.frame) {
      result.frame = before.frame + (after.frame - before.frame) * amount;
    }
    return result;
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
    const motionFrame = Number.isFinite(f.frame) ? f.frame : stopped ? 0 : Number.isFinite(frame) ? frame : 0;
    const art = appearance(f.kind);
    const cadence = art.animation.cadence;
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
    const stride = stopped ? 0 : run ? phase * Math.min(12, 4 + speed * 2) : air ? 6 : 0;
    const motion = motions.get(String(f.motion).toLowerCase()) || state;
    const tilt = /(?:attack|special)(?:[ _]*air)?[ _]*hi/i.test(motion) ? -2.6 :
      /(?:attack|special)(?:[ _]*air)?[ _]*lw/i.test(motion) ? -0.4 :
      /attack_air_b/i.test(motion) ? 1.3 : -1.5;
    return {stride, arm: ledge ? -2.8 : hit ? -2 : dodge ? -1.9 : attack ? tilt * swing - 0.25 : guard ? -0.8 : air ? -0.7 : art.model.stance -stride / 14,
      lean: hit ? -0.45 : dodge ? -0.65 * Math.sin(progress * Math.PI * 2) : attack ? swing * 0.18 : run ? Math.min(0.32, speed * 0.06 + art.model.lean) : art.model.lean,
      sx: guard ? 1.08 : crouch ? 1.12 : air ? 0.94 : 1 + Math.abs(stride) * 0.004,
      sy: crouch ? 0.68 : guard ? 0.84 : air ? 1.03 + Math.min(0.12, Math.abs(Number.isFinite(f.vy) ? f.vy : 0) * 0.02) : 1 - Math.abs(stride) * 0.004,
      bob: ledge ? 25 : stopped ? 0 : run ? -Math.abs(phase) * 3 : !attack && !hit && !guard ? Math.sin(motionFrame * 0.09) * 0.6 : 0,
      alpha: dodge ? 0.5 : 1, rotation:spin ? progress*Math.PI*2 : 0, attack, swing};
  }
  function visualFighter(before, after, amount, frame) {
    const result = interpolateFighter(before,after,amount);
    if (before.motion === after.motion && before.status === after.status) return result;
    if (before.stopped === true || before.damage_stop === true || after.stopped === true || after.damage_stop === true) return result;
    const from = pose(before,frame), to = pose(after,frame);
    const weight = Math.max(0,Math.min(1,amount));
    const eased = weight*weight*(3-2*weight);
    const visualPose = {...from};
    for (const key of ["stride","arm","lean","sx","sy","bob","alpha","rotation","swing"])
      visualPose[key] = from[key] + (to[key]-from[key])*eased;
    return {...result,visualPose};
  }
  return {pose, interpolateFighter, visualFighter};
})();
if (typeof module !== "undefined") module.exports = BattleAnimation;
