"use strict";
const BattleAnimation = (() => {
  const assets = typeof module !== "undefined" ? require("./battle_assets.js") : BattleAssets;
  const appearance = assets.appearance;
  const frozen = f => f.stopped === true || f.damage_stop === true || Number(f.hitstop) > 0 || f.rate === 0;
  const continuousMotion = (a,b) => !frozen(a) && !frozen(b) &&
    ((a.x == null && b.x == null) || Math.hypot(a.x-b.x, a.y-b.y) <= 40);
  const sameAction = (a,b) => a.motion === b.motion && a.status === b.status &&
    (a.status != null || a.status_name === b.status_name);
  function interpolateFighter(before, after, amount) {
    if (!continuousMotion(before,after)) return {...before};
    amount = Number.isFinite(amount) ? Math.max(0,Math.min(1,amount)) : 0;
    const result = {...before, x: before.x + (after.x - before.x) * amount,
      y: before.y + (after.y - before.y) * amount};
    if (sameAction(before,after) &&
        Number.isFinite(before.frame) &&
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
    const hash = BigInt(name.length)<<32n | BigInt((crc^0xffffffff)>>>0);
    motions.set("0x"+hash.toString(16),name);
    motions.set(String(hash),name);
    motions.set(name,name);
  }
  function pose(f, frame) {
    const knownStatus = {0x74:"Pass Fall",0x75:"Cliff Catch Move",0x76:"Cliff Catch",0x77:"Cliff Wait",
      0x78:"Cliff Attack",0x79:"Cliff Climb",0x7a:"Cliff Escape",0x7b:"Cliff Jump",0x7c:"Cliff Jump",0x7d:"Cliff Jump"};
    const state = (knownStatus[f.status] || f.status_name || "").replace(/_/g," ");
    const move = motions.get(String(f.motion).toLowerCase().replace(/^0x0+/, "0x"));
    const motion = move || state;
    const speed = Number.isFinite(f.vx) ? Math.abs(f.vx) : 0;
    const stopped = frozen(f) && !Number.isFinite(f.frame);
    const motionFrame = Number.isFinite(f.frame) ? f.frame : stopped ? 0 : Number.isFinite(frame) ? frame : 0;
    const art = appearance(f.kind);
    const cadence = art.animation.cadence;
    const phase = Math.sin(motionFrame * cadence);

    const air = f.situation === 2 || (f.situation == null && /jump|fall|fly/i.test(state));
    const guard = /guard|shield/i.test(state);
    const hit = /damage|hitstun/i.test(state) || (Number.isFinite(f.reaction) && f.reaction > 0);
    const ledge = f.situation === 1 || /(?:cliff|ledge) (?:wait|catch)/i.test(state);
    const attack = !ledge && !hit && !guard && (!!move || /attack|special|catch|throw/i.test(state) || f.battle?.active_attacks > 0);
    const run = !attack && !hit && !air && /run|dash|walk/i.test(state);
    const crouch = /squat|crouch|landing/i.test(state);
    const launch = /jump squat/i.test(state) ? Math.sin(Math.PI * Math.min(1, Math.max(0,motionFrame / 3))) : 0;
    const held = f.captured === true;
    const climb = f.situation === 6 || /ladder/i.test(state);
    const dodge = /escape|dodge|roll/i.test(state);
    const spin = /attack_air_n/.test(move || "") && [6,12,29,41,55].includes(assets.canonical(f.kind));
    const end = Number.isFinite(f.battle?.motion_end) && f.battle.motion_end > 0 ? f.battle.motion_end : 36;
    const progress = Math.max(0, Math.min(1, motionFrame / end));
    // Favor recorded contact windows. Otherwise ease into a short strike and longer recovery.
    const t = Math.min(1, progress < 0.32 ? progress / 0.32 : (1-progress) / 0.68);
    const swing = f.battle?.active_attacks > 0 ? 1 : t*t*(3-2*t);
    const landing = /landing/i.test(state) ? Math.max(0, 1-motionFrame/8) : 0;
    const getup = /down stand|passive/i.test(state) ? 1-progress : 0;
    const tumble = air && /damage fly roll|tumble/i.test(state);
    const grab = /catch|throw/i.test(state) && !ledge;
    const vertical = Number.isFinite(f.vy) ? Math.tanh(f.vy/2) : 0;
    const stride = stopped || held ? 0 : climb ? phase*6 : run ? phase * Math.min(12, 4 + speed * 2) : air ? 5 + 3*vertical : 0;
    const lift = stopped ? 0 : held ? 4 : climb ? Math.cos(motionFrame*cadence)*8 : run ? Math.cos(motionFrame * cadence) * 6 : air ? 3 + 2*vertical : 0;
    const tilt = /(?:attack|special)(?:[ _]*air)?[ _]*hi/i.test(motion) ? -2.6 :
      /(?:attack|special)(?:[ _]*air)?[ _]*lw/i.test(motion) ? -0.4 :
      /attack[ _]air[ _]b/i.test(motion) ? 1.3 : -1.5;
    return {stride, lift, arm: held ? -1.6 : climb ? -2.5 + phase*0.5 : ledge ? -2.8 : grab ? -1.1 - swing : hit ? -2 : dodge ? -1.9 : attack ? tilt * swing - 0.25 : guard ? -0.8 : air ? -0.7 : art.model.stance -stride / 14,
      lean: hit ? -0.45 : dodge ? -0.65 * Math.sin(progress * Math.PI * 2) : attack ? swing * (tilt > 0 ? -0.22 : 0.22) : air ? -0.14*vertical : run ? Math.min(0.32, speed * 0.06 + art.model.lean) : art.model.lean,
      sx: landing ? 1 + landing*0.22 : guard ? 1.08 : crouch ? 1.12 : air ? 0.94 : 1 + Math.abs(stride) * 0.004,
      sy: held ? 0.82 : launch ? 1-0.24*launch : /landing/i.test(state) ? 1-landing*0.36 : crouch ? 0.68 : guard ? 0.84 : air ? 1.03 + Math.min(0.12, Math.abs(Number.isFinite(f.vy) ? f.vy : 0) * 0.02) : 1 - Math.abs(stride) * 0.004,
      bob: ledge ? 25 : stopped ? 0 : run ? -Math.abs(phase) * 1.6 : !attack && !hit && !guard ? Math.sin(motionFrame * 0.09) * 0.6 : 0,
      alpha: dodge ? 0.5 : 1, rotation: tumble ? motionFrame*0.19 : getup ? -1.35*getup : spin ? progress*Math.PI*2 : 0, attack, swing};
  }
  // Adjacent position deltas are in the same units, unlike engine velocity channels.
  // Limit tangents at reversals so a curve cannot leave the observed segment bounds.
  function curve(a, b, left, right, t) {
    const delta = b - a;
    const tangent = d => d * delta > 0 ? 2 * d * delta / (d + delta) : 0;
    return a + delta*t + t*(1-t)*((1-t)*(tangent(a-left)-delta) - t*(tangent(right-b)-delta));
  }
  function visualFighter(before, after, amount, frame, previous, following) {
    const result = interpolateFighter(before,after,amount);
    if (!continuousMotion(before,after)) return result;
    if (previous && following && Number.isFinite(amount) && amount > 0 && amount < 1) {
      for (const axis of ["x", "y"]) {
        result[axis] = curve(before[axis], after[axis], previous[axis], following[axis], amount);
      }
    }
    if (sameAction(before,after) && before.situation === after.situation && before.frame <= after.frame) return result;
    const from = pose(before,frame), to = pose(after,frame);
    const weight = Number.isFinite(amount) ? Math.max(0,Math.min(1,amount)) : 0;
    const eased = weight*weight*(3-2*weight);
    const visualPose = {...from};
    for (const key of ["stride","lift","arm","lean","sx","sy","bob","alpha","swing"])
      visualPose[key] = from[key] + (to[key]-from[key])*eased;
    // A completed spin and zero rotation are the same orientation.
    const delta = to.rotation - from.rotation;
    visualPose.rotation = from.rotation + Math.atan2(Math.sin(delta),Math.cos(delta))*eased;
    return {...result,visualPose};
  }
  return {pose, interpolateFighter, visualFighter, continuousMotion};
})();
if (typeof module !== "undefined") module.exports = BattleAnimation;
