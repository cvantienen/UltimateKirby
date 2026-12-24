"use strict";
const BattleObjects = (() => {
  function position(object) {
    return Array.isArray(object?.position) && Number.isFinite(object.position[0]) && Number.isFinite(object.position[1]);
  }
  function interpolate(before, after, amount) {
    if (!position(before) || !position(after) || before.id !== after.id || before.kind !== after.kind || before.owner !== after.owner ||
        Math.hypot(before.position[0]-after.position[0], before.position[1]-after.position[1]) > 40)
      return before;
    amount = Number.isFinite(amount) ? Math.max(0,Math.min(1,amount)) : 0;
    return {...before,position:before.position.map((value,index) => index < 2 ? value + (after.position[index] - value)*amount : value)};
  }
  function draw(ctx, object, x, y, labels, paint) {
    const px=x(object.position[0]),py=y(object.position[1]);
    const item = object.id >>> 28 === 4;
    ctx.save();ctx.translate(px,py);
    if (!item && Array.isArray(object.velocity) && object.velocity.slice(0,2).every(Number.isFinite))
      ctx.rotate(-Math.atan2(object.velocity[1],object.velocity[0]));
    ctx.fillStyle=item ? "#a5d7ff" : "#ffd18a";ctx.strokeStyle="#172338";ctx.lineWidth=1.5;
    ctx.beginPath();
    if (item) ctx.rect(-5,-5,10,10);
    else ctx.ellipse(0,0,6,4,0,0,Math.PI*2);
    ctx.fill();ctx.stroke();ctx.restore();
    if(labels) paint("text",{x:px+9,y:py,fill:item?"#a5d7ff":"#ffd18a","font-size":11},
      `${item ? "Item" : "Attack-observed object"} ${object.id} · kind ${object.kind}`);
  }
  return {position,interpolate,draw};
})();
if(typeof module !== "undefined") module.exports=BattleObjects;
