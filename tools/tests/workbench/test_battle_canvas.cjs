"use strict";
const {test} = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");
const path = require("node:path");
const renderer = require("../../workbench_ui/battle_canvas.js");
function context() {
  const calls = [];
  const ctx = new Proxy({calls,globalAlpha:1,createLinearGradient:()=>({addColorStop(){}})}, {get(target, name) {
    if (name in target) return target[name];
    return (...args) => { assert.ok(args.filter((a) => typeof a === "number").every(Number.isFinite)); calls.push([name, ...args]); };
  }});
  return ctx;
}
test("roster renders layered silhouettes, flips, and responds to recorded action state", () => {
  for (let kind = 0; kind <= 0x5d; kind++) {
    const ctx = context();
    renderer.drawFighter(ctx, {kind, facing:-1, status_name:"RUN", vx:3}, 80, 90, 4);
    assert.ok(ctx.calls.some(([op]) => op === "fill"));
    assert.ok(ctx.calls.some(([op]) => op === "restore"));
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
test('full cast renders distinct deterministic silhouettes in every core pose',()=>{
  const signatures=new Set();
  for(let kind=0;kind<94;kind++){
    for(const status_name of ['WAIT','RUN','JUMP','GUARD','ATTACK','DAMAGE']){
      const f={kind,status_name,frame:8,vx:2,facing:1};const snapshot=JSON.stringify(f);
      const first=context();renderer.drawFighter(first,f,0,0,8);
      const second=context();renderer.drawFighter(second,f,0,0,8);
      assert.deepEqual(first.calls,second.calls);assert.equal(JSON.stringify(f),snapshot);
      assert.equal(first.calls.filter(([op])=>op==='save').length,first.calls.filter(([op])=>op==='restore').length);
      if(status_name==='WAIT')signatures.add(JSON.stringify(first.calls));
    }
  }
  assert.ok(signatures.size>=88,'Only intentional alternate/enemy models may share silhouettes');
});
test('individual proportions and stance overrides are validated and used',()=>{
  const assets=require('../../workbench_ui/battle_assets.js');
  const original=require('../../workbench_ui/battle_assets/fighters.json')['fighters/mario.json'];
  const before=context();renderer.drawFighter(before,{kind:0,status_name:'WAIT'},0,0,0);
  assets.register({...original,model:{...original.model,head:1.5,shoulders:1.5,stance:-1}});
  const after=context();renderer.drawFighter(after,{kind:0,status_name:'WAIT'},0,0,0);
  assert.notDeepEqual(after.calls,before.calls);assert.equal(renderer.pose({kind:0,status_name:'WAIT'},0).arm,-1);
  assets.register({...original,model:{head:NaN,legs:-4}});
  assert.equal(assets.appearance(0).model.head,1);assert.equal(assets.appearance(0).model.legs,1);
  assets.register(original);
});
test('hitstop and missing motion frames keep poses deterministic',()=>{
  const stopped={kind:0,status_name:'RUN',stopped:true,vx:3};
  assert.equal(renderer.pose(stopped,4).stride,0);
  assert.equal(renderer.pose(stopped,4).bob,0);
  assert.deepEqual(renderer.pose(stopped,4),renderer.pose(stopped,200));
  const run={kind:0,status_name:'RUN',vx:3};
  assert.notEqual(renderer.pose(run,4).stride,renderer.pose(run,10).stride);
});
test('visual transitions blend poses without modifying telemetry or crossing hitstop',()=>{
  const before={kind:0,status:0,status_name:'Wait',motion:'0x1',frame:3,x:0,y:0};
  const after={...before,status:1,status_name:'Run',motion:'0x2',vx:3,x:10};
  const snapshot=JSON.stringify([before,after]);
  const mixed=renderer.visualFighter(before,after,0.5,12);
  assert.equal(mixed.x,5);assert.equal(mixed.status,0);assert.equal(mixed.frame,3);
  assert.ok(mixed.visualPose);assert.equal(JSON.stringify([before,after]),snapshot);
  assert.equal(renderer.visualFighter({...before,stopped:true},after,0.5,12).visualPose,undefined);
});
test('character asset overrides invalidate only their own cached appearance',()=>{
  const assets=require('../../workbench_ui/battle_assets.js');
  const kirby=require('../../workbench_ui/battle_assets/fighters.json')['fighters/kirby.json'];
  const mario=assets.appearance(0);
  assets.register({...kirby,body:'#123456',height:15});
  assert.equal(assets.appearance(6).body,'#123456');assert.equal(assets.appearance(0),mario);
  assert.equal(assets.fighterMetrics({kind:6,battle:{scale:2}}).height,30);
  assert.throws(()=>assets.register({...kirby,height:NaN}),/Invalid fighter/);
  assets.register(kirby);
});
test('curved motion eases into a reversal without exceeding either endpoint',()=>{
  const a={x:0,y:4,frame:1}, b={x:10,y:4,frame:2};
  const sample = t => renderer.visualFighter(a,b,t,0,{x:-10,y:0},{x:8,y:8});
  assert.ok(sample(0.5).x>5);
  for(let i=0;i<=20;i++) {
    const point=sample(i/20);
    assert.ok(point.x>=0 && point.x<=10);
    assert.equal(point.y,4);
  }
});
test('object smoothing retains identity and raw coordinates',()=>{
  const objects=require('../../workbench_ui/battle_objects.js');
  const before={id:0x10000001,kind:1,owner:'0',position:[0,0,3]};
  const after={...before,position:[10,20,3]};
  assert.deepEqual(objects.interpolate(before,after,0.5).position,[5,10,3]);
  assert.equal(objects.interpolate(before,{...after,owner:'2'},0.5),before);
  assert.deepEqual(before.position,[0,0,3]);
  assert.deepEqual(objects.interpolate(before,after,NaN).position,[0,0,3]);
  assert.deepEqual(objects.interpolate(before,after,2).position,[10,20,3]);
});
test("stage cover crop fills the canvas without distorting image aspect ratio", () => {
  const ctx = context();
  renderer.drawImageCover(ctx, {naturalWidth:400, naturalHeight:400}, 800, 360);
  const [, , x, y, width, height] = ctx.calls[0];
  assert.deepEqual([x,y,width,height], [0,-220,800,800]);
});
test('stage backdrops cover every viewport shape and invalid images use fallback',()=>{
  for(const [naturalWidth,naturalHeight] of [[108,90],[1920,1080],[2000,400],[400,2000]]){
    const ctx=context(),info=renderer.stageInfo(0),view=renderer.camera([],info);
    renderer.drawStage(ctx,info,{naturalWidth,naturalHeight},view.x,view.y);
    const [,image,x,y,width,height]=ctx.calls.find(([op])=>op==='drawImage');
    assert.ok(width>=800 && height>=450);
    assert.ok(x<=0 && y<=0 && x+width>=800 && y+height>=450);
    assert.ok(Math.abs(width/height-image.naturalWidth/image.naturalHeight)<1e-9);
    assert.ok(ctx.calls.some(([op])=>op==='clip'));
  }
  for(const image of [null,{naturalWidth:0,naturalHeight:90},{naturalWidth:108,naturalHeight:NaN}]){
    const ctx=context(),info=renderer.stageInfo(0),view=renderer.camera([],info);
    renderer.drawStage(ctx,info,image,view.x,view.y);
    assert.ok(!ctx.calls.some(([op])=>op==='drawImage'));
    assert.ok(ctx.calls.some(([op])=>op==='fillRect'));
  }
});
function battleHarness() {
  const ctx = context();
  const elements = new Map();
  const element = (id) => {
    if (!elements.has(id)) elements.set(id, {checked:true, value:"", width:800, height:360,
      style:{}, append(child){this.lastElementChild = child;},
      addEventListener(){}, getContext:() => ctx, replaceChildren(){}, classList:{toggle(){}}});
    return elements.get(id);
  };
  const storage = new Map();
  const sandbox = {createBattleDashboard:()=>({update(){},reset(){},markers(){}}),
    BattleCanvas:renderer, BattleObjects:require('../../workbench_ui/battle_objects.js'),BattleEffects:require('../../workbench_ui/battle_effects.js'), performance:{now:()=>500}, document:{querySelectorAll:()=>[],getElementById:element, addEventListener(){}},
    window:{devicePixelRatio:1,addEventListener(){}}, localStorage:{getItem:(key) => storage.get(key)},
    Path2D:class {}, Image:class {constructor(){this.complete=true;this.naturalWidth=800;this.naturalHeight=360;}},
    requestAnimationFrame(){}, fetch:async () => {throw Error("offline fixture");}, URLSearchParams,
    console, setTimeout, setInterval(){}, BATTLE_TOKEN:"fixture", BATTLE_OFFLINE:false};
  sandbox.document.createElement = () => element(Symbol());
  vm.createContext(sandbox);
  vm.runInContext(fs.readFileSync(path.join(__dirname,"../../workbench_ui/battle.js"),"utf8"),sandbox);
  return {ctx, sandbox, element, storage, run:(code) => vm.runInContext(code,sandbox)};
}
test('spectator inputs stay with their object and update, including ID zero and missing axes', () => {
  const h = battleHarness();
  vm.runInContext(fs.readFileSync(path.join(__dirname,'../../workbench_ui/battle_dashboard.js'),'utf8'), h.sandbox);
  const fighters = [0,65536,131072,196608].map(id=>({id,situation:0}));
  const queries = [];
  for (const {id} of fighters) {
    const q = {source:'native',provenance:'game_consumed_input',object:id,update:'2'};
    for (let i=0;i<18;i++) queries.push({...q,name:'effective_button_on',button_name:String(i),value:id===0 && i===0});
    for (const name of ['effective_stick_x','effective_stick_y','sub_stick_x','sub_stick_y'])
      queries.push({...q,name,value:0,update:id===196608 && name==='sub_stick_y'?'1':'2'});
  }
  h.sandbox.row = {fighters,queries,update:'2',scene:{buttons:999}};
  assert.equal(h.run('inputCoverage(row)'), '3/4 active');
  assert.equal(h.run(`gameInputs(row,0).buttons.get('0')`),true);
  assert.equal(h.run(`gameInputs(row,65536).buttons.get('0')`),false);
  assert.equal(h.run('gameInputs(row,196608).sticks[3]'),undefined);
});
test('menu focus follows D-pad edges, not held samples, and resets on a new scene', () => {
  const h = battleHarness();
  h.element('screen-pin').checked = false;
  h.run(`records = [0,2,2,0,4].map((buttons,index)=>({index, time_us:index*16000, noFrame:true,
    scene:{context:'Quickplay',buttons}}));`);
  const focus = i => {
    h.ctx.calls.length = 0;
    h.run(`renderArena(records[${i}])`);
    return h.ctx.calls.filter(([op]) => op === 'translate').at(-1).slice(1);
  };
  assert.deepEqual(focus(2), [560,203]);
  assert.deepEqual(focus(4), [400,340]);
  assert.deepEqual(focus(0), [240,203]);
  h.run(`records.push({index:5,time_us:80000,noFrame:true,scene:{context:'Battle Arena',buttons:0}})`);
  assert.deepEqual(focus(5), [462.5,160.5]);
});
test('local menu import scales a selected screenshot crop, supports custom boxes and removal', async () => {
  const h = battleHarness(), arena = h.element('arena'), preview = h.element('screen-preview');
  let closed = false;
  h.sandbox.createImageBitmap = async () => ({width:1600,height:900,close(){closed=true;}});
  await h.element('screen-file').onchange({target:{files:[{type:'image/png',size:120}]}});
  preview.setPointerCapture = () => {};
  preview.getBoundingClientRect = arena.getBoundingClientRect = () => ({left:0,top:0,width:400,height:225});
  preview.onpointerdown({clientX:120,clientY:90});
  preview.onpointerup({clientX:20,clientY:30});
  const crop = () => h.ctx.calls.filter(([op,...args])=>op==='drawImage' && args.length===9).at(-1);
  assert.deepEqual(crop().slice(2,6),[80,120,400,240]);
  h.element('screen-reset').onclick();
  arena.onpointermove({clientX:300,clientY:160});
  assert.deepEqual(crop().slice(2,6),[794,554,726,206]);
  h.ctx.calls.length = 0;
  h.element('screen-remove').onclick();
  assert.ok(closed && !crop());
  assert.ok(h.ctx.calls.some(([op,text])=>op==='fillText' && text==='Smash'));
});
test('record toggle ignores late polls and stops the same live clip', async () => {
  const h = battleHarness(), calls = [];
  h.sandbox.setTimeout = () => {};
  let resolvePoll;
  h.sandbox.fetch = async (_, options) => {
    const {operation, token} = JSON.parse(options.body);
    calls.push([operation, token]);
    if (operation === 'poll') return new Promise(resolve => { resolvePoll = resolve; });
    return {ok:true, json:async () => ({status:'Live', filename:'a.kbtm', recording:operation === 'start_recording'})};
  };
  const pending = h.run(`tcp = {live:true, token:'clip'}; pollTCP(tcp)`);
  const button = h.element('record-toggle');
  const starting = button.onclick();
  assert.equal(button.disabled, true);
  await starting;
  resolvePoll({ok:true, json:async () => ({status:'Live', recording:false})});
  await pending;
  assert.equal(button.textContent, 'Stop recording');
  for (const id of ['tcp-connect', 'tcp-file', 'library', 'import']) assert.equal(h.element(id).disabled, true);
  await button.onclick();
  assert.equal(button.textContent, 'Start recording');
  for (const id of ['tcp-file', 'library', 'import']) assert.equal(h.element(id).disabled, false);
  assert.equal(h.element('tcp-connect').disabled, true);
  assert.match(h.element('record-status').textContent, /Saved .*Downloads\/a\.kbtm/);
  assert.deepEqual(calls, [['poll','clip'], ['start_recording','clip'], ['stop_recording','clip']]);
});

test("arena redraw clears canvas, draws stage before fighters, and scales recorded shields", () => {
  const h = battleHarness();
  h.run(`stageAssets.set('battlefield', '/stage.png');
    globalThis.fixture = {index:4,time_us:100000,stage:0,fighters:[
      {id:1,kind:0,slot:0,x:0,y:0,facing:1,status_name:'GUARD',shield:[25,50],situation:0}]};
    renderArena(fixture);`);
  const ops = h.ctx.calls;
  assert.ok(ops.findIndex(([op]) => op === "clearRect") < ops.findIndex(([op]) => op === "drawImage"));
  assert.ok(ops.findIndex(([op]) => op === "drawImage") < ops.findIndex(([op]) => op === "roundRect"));
  const shield = ops.find(([op, , , rx, ry]) => op === 'ellipse' && rx > 10 && ry > rx);
  assert.ok(shield);
  const partialRadius = shield[3];
  h.ctx.calls.length = 0;
  h.run("fixture.fighters[0].shield=[50,50]; renderArena(fixture);");
  const full = h.ctx.calls.find(([op, , , rx, ry]) => op === 'ellipse' && rx > 10 && ry > rx);
  assert.ok(full[3] > partialRadius);
  assert.ok(Math.abs(partialRadius / full[3] - 0.65) < 1e-9);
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

test("recorded hitstop holds the running pose and prevents frame blending at entry",()=>{
  const run={kind:0,status_name:"RUN",frame:5,vx:3,x:0,y:0};
  const stopped={...run,damage_stop:true};
  assert.deepEqual(renderer.pose(run,1),renderer.pose(stopped,99));
  assert.equal(renderer.visualFighter(run,{...stopped,frame:9},0.5,1).frame,5);
  assert.equal(renderer.pose({status_name:"CLIFF_CATCH"},1).attack,false);
  const before={...run,status_name:"WAIT"};
  assert.ok(renderer.visualFighter(before,run,0.5,2).visualPose);
  assert.deepEqual(renderer.visualFighter(before,run,NaN,2).visualPose,renderer.pose(before,2));
});
test("directional poses use recorded motion and avoid unwinding completed spins",()=>{
  const f={kind:6,frame:36,status_name:"ATTACK_AIR",battle:{motion_end:36,active_attacks:1}};
  assert.ok(renderer.pose({...f,motion:"attack_air_hi"},0).arm < renderer.pose({...f,motion:"attack_air_lw"},0).arm);
  const spin={...f,motion:"attack_air_n"};
  const mixed=renderer.visualFighter(spin,{...f,motion:"wait",frame:0},0.5,20);
  assert.ok(Math.abs(mixed.visualPose.rotation-2*Math.PI)<1e-8);
});
test("platform lips align with stage coordinates and omega stays flat",()=>{
  for(const [id,count] of [[0,3],[1,0],[2,5],[3,0],[347,2],[7,3]]) {
    const ctx=context(), info=renderer.stageInfo(id), view=renderer.camera([],info);
    renderer.drawStage(ctx,info,null,view.x,view.y);
    const lips=ctx.calls.filter(([op,x,y,w,h])=>op==="fillRect" && Math.abs(h-view.scale*0.52)<1e-8);
    assert.equal(lips.length,count+1);
    assert.equal(lips[0][2],view.y(0));
    if(count) assert.equal(lips[1][2],view.y(27));
  }
});
test("roster animates across a step and holds the recorded frame during stops",()=>{
  const draw=f=>{const ctx=context();renderer.drawFighter(ctx,f,0,0,0);return ctx.calls;};
  for(let kind=0;kind<94;kind++){
    const f={kind,status_name:"RUN",frame:1,vx:3};
    assert.notDeepEqual(draw(f),draw({...f,frame:5}),String(kind));
    assert.deepEqual(draw(f),draw({...f,stopped:true}),String(kind));
  }
});
test('paused seeks follow the timeline in both directions unless browsing manually', () => {
  const h = battleHarness();
  const requests = [];
  h.sandbox.events = (start, around) => requests.push([start, around]);
  h.run(`summary = {count:300}; eventTotal = 300; eventStart = 100;
    eventButtons = [100,199].map(index => ({dataset:{index},classList:{add(){},remove(){}}}));
    revealEvent = () => {}; selected = 250; highlightEvent(); selected = 0; highlightEvent();
    $('events-follow').checked = false; selected = 299; highlightEvent()`);
  assert.deepEqual(requests, [[0,true],[0,true]]);
});

test("speed changes keep playback at the displayed timestamp",()=>{
  const h=battleHarness();
  assert.equal(h.run('playing=true; visualTime=23456; $("speed").onchange(); playing && playTime===23456 && playOrigin===500'),true);
});

test("playback does not interpolate across skipped global ticks and accepts wraparound", () => {
  const h = battleHarness();
  h.run('globalThis.pair = [{index:0,time_us:0}, {index:1,time_us:17000}]');
  for (const [index, continuous] of [['9,11', false], ['9,10', true], ['4294967295,0', true], ['-,-', true]]) {
    h.sandbox.counterIndex = index;
    assert.equal(h.run('globalCounters = counterIndex.split(","); continuousSamples(...pair)'), continuous);
  }
});
