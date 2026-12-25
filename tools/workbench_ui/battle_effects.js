"use strict";
const BattleEffects = (() => {
  const finite = Number.isFinite;
  function draw({f,px,py,height,centerY,color,row,time,records,sampleOffset,paint,continuousSamples,continuousFighter}) {
      const shield = Array.isArray(f.shield) && finite(f.shield[0]) && finite(f.shield[1]) && f.shield[1] > 0
        ? Math.max(0, Math.min(1, f.shield[0] / f.shield[1])) : null;
      if (/guard|shield/i.test(f.status_name || "") && !/break|off/i.test(f.status_name)) {
        const radius = height * (shield == null ? 1 : 0.3 + 0.7 * shield);
        const stun = finite(f.shield_stun) && f.shield_stun > 0;
        paint("ellipse", {cx:px, cy:centerY, rx:radius*0.6, ry:radius*0.65, fill:color,
          "fill-opacity":stun ? 0.38 : 0.18, stroke:stun ? "#fff7d9" : color, "stroke-width":stun ? 3 : 2,
          "stroke-dasharray":shield == null ? "4 4" : "none", "data-cue":"inferred-shield"});
        paint("ellipse", {cx:px-radius*0.23, cy:centerY-radius*0.42, rx:radius*0.13, ry:radius*0.055,
          fill:"#ffffff", opacity:0.65});
      }
      if (shield != null) {
        paint("path", {d: `M ${px - 22} ${py + 13} h 44`, stroke: "#273448", "stroke-width": 4});
        paint("path", {d: `M ${px - 22} ${py + 13} h ${44 * shield}`, stroke: color, "stroke-width": 4,
          "data-cue": "shield-health"});
      }
      if (finite(f.frame) && f.frame >= 0 && f.frame < 10 && /landing|jump squat|dash/i.test(f.status_name || "")) {
        const t = f.frame / 10;
        for (const side of [-1, 1])
          paint("ellipse", {cx:px+side*height*(0.12+t*0.42), cy:py-height*t*0.07,
            rx:height*(0.06+t*0.11), ry:height*(0.04+t*0.05), fill:"#e5efff", opacity:0.55*(1-t)});
      }
      let damageTime = null;
      let newer = row, current = f;
      let offset = sampleOffset;
      while (offset > 0 && time - newer.time_us < 180000) {
        const older = records[--offset], previous = older.fighters.find(item => item.id === f.id);
        if (!continuousSamples(older, newer) || !continuousFighter(previous, current)) break;
        if (finite(current.damage) && finite(previous.damage) && current.damage > previous.damage) {
          damageTime = newer.time_us; break;
        }
        newer = older; current = previous;
      }
      const damageRise = damageTime !== null;
      const age = damageRise ? Math.max(0, time - damageTime) : 180000;
      if (damageRise && age < 180000) {
        const progress = age / 180000;
        for (let i = 0; i < 8; i++) {
          const angle = i * Math.PI / 4, inner = height * (0.35 + progress * 0.2), outer = inner + height * 0.2;
          paint("line", {x1: px + Math.cos(angle) * inner, y1: centerY + Math.sin(angle) * inner,
            x2: px + Math.cos(angle) * outer, y2: centerY + Math.sin(angle) * outer,
            stroke: "#ffe0a1", "stroke-width": 3, opacity: 1 - progress, "data-cue": "inferred-damage-spark"});
        }
      }
      if ((f.damage_stop === true || (finite(f.reaction) && f.reaction > 0) || /damage/i.test(f.status_name || "")) &&
          finite(f.vx) && finite(f.vy) && Math.hypot(f.vx, f.vy) > 0) {
        const length = Math.hypot(f.vx, f.vy), scale = Math.min(55 / length, 8);
        const dx = f.vx * scale, dy = -f.vy * scale;
        paint("path", {d: `M ${px} ${py} l ${dx} ${dy} m ${-dx * 0.22 - dy * 0.15} ${-dy * 0.22 + dx * 0.15} l ${dx * 0.22 + dy * 0.15} ${dy * 0.22 - dx * 0.15} l ${-dx * 0.22 + dy * 0.15} ${-dy * 0.22 - dx * 0.15}`,
          fill: "none", stroke: "#ffd18a", "stroke-width": 2, "data-cue": "inferred-knockback"});
      }
      if (finite(f.battle?.active_attacks) && f.battle.active_attacks > 0)
        paint("ellipse", {cx: px, cy: centerY, rx: height * 0.55, ry: height * 0.5, fill: "none", stroke: "#ffb36b",
          "stroke-width": 2, "stroke-dasharray": "3 6", "data-cue": "inferred-attack-activity"});
      if (f.captured === true) {
        paint("ellipse", {cx:px, cy:centerY, rx:height*0.46, ry:height*0.23, fill:"none", stroke:"#e7acff",
          "stroke-width":2, "data-cue":"observed-capture"});
      }
      if (f.stopped === true || f.damage_stop === true || Number(f.hitstop) > 0)
        paint("path", {d: `M ${px - 8} ${py - 48} v 9 m 6 -9 v 9`, stroke: "#ffe0a1", "stroke-width": 3,
          "data-cue": "observed-stop"});
  }
  return {draw};
})();
if (typeof module !== "undefined") module.exports = BattleEffects;
