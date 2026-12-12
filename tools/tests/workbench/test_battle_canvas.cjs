"use strict";
const {test} = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");
const path = require("node:path");
const renderer = require("../../workbench_ui/battle_canvas.js");
function context() {
  const calls = [];
  const ctx = new Proxy({calls}, {get(target, name) {
    if (name in target) return target[name];
    return (...args) => { assert.ok(args.filter((a) => typeof a === "number").every(Number.isFinite)); calls.push([name, ...args]); };
  }});
  return ctx;
}
test("roster renders layered silhouettes, flips, and responds to recorded action state", () => {
  for (let kind = 0; kind <= 0x5d; kind++) {
    const ctx = context();
    renderer.drawFighter(ctx, {kind, facing:-1, status_name:"RUN", vx:3}, 80, 90, 4);
    assert.ok(ctx.calls.filter(([op]) => op === "fill").length > 8);
    assert.ok(ctx.calls.some(([op, x]) => op === "scale" && x < 0));
  }
  assert.equal(renderer.profile(0x73)[0], "Pyra");
  const idle = renderer.pose({status_name:"WAIT"}, 4);
  const run = renderer.pose({status_name:"RUN", vx:3}, 4);
  assert.notEqual(run.stride, idle.stride);
  assert.equal(renderer.pose({status_name:"RUN", stopped:true}, 4).stride, 0);
  assert.ok(renderer.pose({status_name:"GUARD"}, 4).sy < idle.sy);
  assert.notEqual(renderer.pose({status_name:"ATTACK"}, 4).arm, idle.arm);
  assert.deepEqual(renderer.pose({status_name:"RUN", vx:3}, 4), run);
  assert.deepEqual(renderer.pose({status_name:"RUN", frame:6}, 4), renderer.pose({status_name:"RUN", frame:6}, 20));
  renderer.drawFighter(context(), {kind:999}, 0, 0, 0);
});
test("stage cover crop fills the canvas without distorting image aspect ratio", () => {
  const ctx = context();
  renderer.drawImageCover(ctx, {naturalWidth:400, naturalHeight:400}, 800, 360);
  const [, , x, y, width, height] = ctx.calls[0];
  assert.deepEqual([x,y,width,height], [0,-220,800,800]);
});
function battleHarness() {
  const ctx = context();
  const elements = new Map();
  const element = (id) => {
    if (!elements.has(id)) elements.set(id, {checked:true, value:"", width:800, height:360,
      addEventListener(){}, getContext:() => ctx, replaceChildren(){}, classList:{toggle(){}}});
    return elements.get(id);
  };
  const storage = new Map();
  const sandbox = {BattleCanvas:renderer, document:{getElementById:element, addEventListener(){}},
    window:{devicePixelRatio:1}, localStorage:{getItem:(key) => storage.get(key)},
    Path2D:class {}, Image:class {constructor(){this.complete=true;this.naturalWidth=800;this.naturalHeight=360;}},
    requestAnimationFrame(){}, fetch:async () => {throw Error("offline fixture");}, URLSearchParams,
    console, setTimeout, setInterval(){}, BATTLE_TOKEN:"fixture", BATTLE_OFFLINE:false};
  vm.createContext(sandbox);
  vm.runInContext(fs.readFileSync(path.join(__dirname,"../../workbench_ui/battle.js"),"utf8"),sandbox);
  return {ctx, sandbox, element, storage, run:(code) => vm.runInContext(code,sandbox)};
}
test("arena redraw clears canvas, draws stage before fighters, and scales recorded shields", () => {
  const h = battleHarness();
  h.run(`stageAssets.set('battlefield', '/stage.png');
    globalThis.fixture = {index:4,time_us:100000,stage:'Battlefield',fighters:[
      {id:1,kind:0,slot:0,x:0,y:0,facing:1,status_name:'GUARD',shield:[25,50],situation:0}]};
    renderArena(fixture);`);
  const ops = h.ctx.calls;
  assert.ok(ops.findIndex(([op]) => op === "clearRect") < ops.findIndex(([op]) => op === "drawImage"));
  assert.ok(ops.findIndex(([op]) => op === "drawImage") < ops.findIndex(([op]) => op === "roundRect"));
  assert.ok(ops.some(([op, , , rx, ry]) => op === "ellipse" && Math.abs(rx - 19.5) < 1e-9 && Math.abs(ry - 22.1) < 1e-9));
  h.ctx.calls.length = 0;
  h.run("fixture.fighters[0].shield=[50,50]; renderArena(fixture);");
  assert.ok(h.ctx.calls.some(([op, , , rx, ry]) => op === "ellipse" && rx === 30 && ry === 34));
  h.storage.set("battle-stage:2", "/stage.png");
  assert.equal(h.run("recordedStageArt({stage:2})"), "/stage.png");
  h.storage.set("battle-stage:3", "https://invalid.example/image.png");
  assert.equal(h.run("recordedStageArt({stage:3})"), null);
});
test("local attack geometry remains a labeled inset; unavailable hurt status is not a volume", () => {
  const h = battleHarness();
  h.run(`renderRecordedGeometry({geometry:[
    {object:1,kind:'attack',availability:'available',coordinate_space:'local',values:{start:[0,1,2],end:[0,2,3],radius:2}},
    {object:1,kind:'indexed_hurt_status',availability:'available',coordinate_space:'not_geometry',values:{status:0}}
  ]}, value => value+400, value => 300-value);`);
  assert.equal(h.ctx.calls.filter(([op]) => op === "stroke").length, 1);
  assert.ok(h.ctx.calls.some(([op,text]) => op === "fillText" && text.includes("not world aligned")));
});
