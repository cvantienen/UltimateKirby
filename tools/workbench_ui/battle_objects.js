"use strict";
const BattleObjects = (() => {
  function position(object) {
    return Array.isArray(object?.position) && Number.isFinite(object.position[0]) && Number.isFinite(object.position[1]);
  }
  function continuous(before, after) {
    return position(before) && position(after) && before.id === after.id && before.kind === after.kind &&
      before.owner === after.owner && Math.hypot(before.position[0]-after.position[0], before.position[1]-after.position[1]) <= 40;
  }
  function interpolate(before, after, amount) {
    if (!continuous(before, after)) return before;
    amount = Number.isFinite(amount) ? Math.max(0,Math.min(1,amount)) : 0;
    return {...before,position:before.position.map((value,index) => index < 2 ? value + (after.position[index] - value)*amount : value)};
  }
  function draw(ctx, object, x, y, labels, paint) {
    const px=x(object.position[0]),py=y(object.position[1]);
    const item = object.id >>> 28 === 4;
    const [vx, vy] = Array.isArray(object.velocity) ? object.velocity : [];
    const speed = Number.isFinite(vx) && Number.isFinite(vy) ? Math.hypot(vx,vy) : 0;
    const active = object.active_attacks > 0;
    ctx.save(); ctx.translate(px,py);
    if (speed > 0) ctx.rotate(-Math.atan2(vy,vx));
    const tint = item ? "#a5d7ff" : "#ffd18a";
    if (speed > 0.1) {
      const length = Math.min(38, 8 + speed * 4);
      const wake = ctx.createLinearGradient(-length,0,0,0);
      wake.addColorStop(0, tint+"00"); wake.addColorStop(1, tint+"ba");
      ctx.fillStyle=wake; ctx.beginPath(); ctx.moveTo(-length,0); ctx.lineTo(0,-4); ctx.lineTo(0,4); ctx.fill();
    }
    if (active) {
      ctx.strokeStyle="#ff9555"; ctx.lineWidth=1.5;
      ctx.beginPath(); ctx.arc(0,0,10,0,Math.PI*2); ctx.stroke();
    }
    ctx.fillStyle=tint;ctx.strokeStyle="#172338";ctx.lineWidth=1.5;
    ctx.beginPath();
    if (item) { ctx.rotate(Math.PI/4); ctx.rect(-5,-5,10,10); }
    else ctx.ellipse(0,0,6,4,0,0,Math.PI*2);
    ctx.fill();ctx.stroke();ctx.fillStyle="#fffffa";ctx.fillRect(-2,-2,4,3);ctx.restore();
    if(labels) paint("text",{x:px+9,y:py,fill:item?"#a5d7ff":"#ffd18a","font-size":11},
      `${item ? "Item" : "Attack-observed object"} ${object.id} · kind ${object.kind}`);
  }
  return {position,continuous,interpolate,draw};
})();
if(typeof module !== "undefined") module.exports=BattleObjects;
