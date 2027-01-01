const {test} = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const {JSDOM} = require('../../workbench_ui/node_modules/jsdom');
const root = path.resolve(__dirname,'../../workbench_ui');
const definitions = require('../../workbench_ui/battle_assets/fighters.json');
const summary = {duration_us:500000,count:3,finish:'Ended',event_count:1,gaps:'0',omitted_callbacks:'0',warnings:[],input_recorded:false};
const rows = Array.from({length:3},(_,index)=>({index,update:String(index+1),time_us:index*250000,stage:null,fighters:[{slot:0,id:42,name:'<unsafe>',status_name:'Wait',status:0,damage:index*10,x:index*5,y:0,vx:0,vy:0,facing:1,frame:0,motion:'0x123'}]}));
async function setup(offline=false, logSummary=summary, logRows=rows) {
  const dom = new JSDOM(fs.readFileSync(path.join(root,'battle.html'),'utf8').replace('__TOKEN__','"test-token"').replace('__OFFLINE__',String(offline)),{runScripts:'outside-only',url:'http://127.0.0.1:9000/battle/'});
  dom.window.BATTLE_TOKEN='test-token';dom.window.BATTLE_OFFLINE=offline;
  const calls=[],downloads=[]; let frame;
  dom.window.URL.createObjectURL=blob=>{downloads.push(blob);return 'blob:test';};dom.window.URL.revokeObjectURL=()=>{};
  dom.window.HTMLAnchorElement.prototype.click=function(){downloads.push(this.download);};
  let poll;
  dom.window.requestAnimationFrame = callback => {frame=callback;}; dom.window.setInterval=callback=>{poll=callback;return 0;};
  dom.window.fetch=async (url,options)=>{
    calls.push({url,options});let result;
    if(url==='/ui/battle_assets/manifest.json')result=require('../../workbench_ui/battle_assets/manifest.json');
    else if(url.startsWith('/ui/battle_assets/fighters/'))result=definitions[url.slice('/ui/battle_assets/'.length)];
    else if(url==='/ui/smash-ultimate-assets/catalog.json')result={fighters:[{kind:6,path:'portraits/full/kirby.png'}],stages:[{name:'Battlefield',path:'stages/BattlefieldIconSSBU.png'},{name:'Jungle Japes',path:'stages/JungleJapesIconSSBU.png'}]};
    else if(url==='/api/battle/library')result={logs:[{id:'abc',bytes:1000}]};
    else if(url==='/api/battle')result={id:'abc'};
    else {const query=new URL(url,dom.window.location).searchParams;const start=query.has('time_us')?Math.min(2,Math.floor(Number(query.get('time_us'))/250000)):Number(query.get('start')||0);result={summary:logSummary,start,records:logRows.slice(start),event_start:0,event_total:1,events:[{index:1,time_us:250000,type:'damage',text:'Observed damage increase'}]};}
    return {ok:true,json:async()=>result,blob:async()=>new dom.window.Blob(['raw binary'])};
  };
  const draws=[];
  const context=new Proxy({globalAlpha:1,createLinearGradient:()=>({addColorStop(){}})}, {
    get(target,key){return key in target ? target[key] : (...args)=>{draws.push({method:key,args});};}
  });
  dom.window.HTMLCanvasElement.prototype.getContext=()=>context;
  dom.window.Path2D=class {constructor(path){this.path=path;}};
  for(const [file,symbol] of Object.entries({battle_assets:'BattleAssets',battle_animation:'BattleAnimation',battle_fighters:'BattleFighters',battle_stages:'BattleStages',battle_objects:'BattleObjects',battle_effects:'BattleEffects',battle_canvas:'BattleCanvas'}))
    dom.window.eval(fs.readFileSync(path.join(root,file+'.js'),'utf8')+`\nwindow.${symbol}=${symbol};`);
  const manifest=require('../../workbench_ui/battle_assets/manifest.json');
  for(const entry of manifest.fighters)dom.window.BattleAssets.register(definitions[entry.path]);
  dom.window.eval(fs.readFileSync(path.join(root,'battle_dashboard.js'),'utf8') + '\n' +
    fs.readFileSync(path.join(root,'battle.js'),'utf8') + '\nwindow.__battleTestEval = expression => eval(expression);');
  dom.window.__paintCalls=[];dom.window.__fighterCalls=[];
  dom.window.__battleTestEval('const originalPaint=paint; paint=(tag,a,text)=>{window.__paintCalls.push({tag,a,text});originalPaint(tag,a,text);}; const originalFighter=BattleCanvas.drawFighter; BattleCanvas.drawFighter=(ctx,f,...rest)=>{window.__fighterCalls.push({...f});originalFighter(ctx,f,...rest);};');
  const flush=()=>new Promise(resolve=>setImmediate(resolve)); await flush();
  return {dom,calls,downloads,draws,flush,poll:()=>poll(),tick:()=>frame(dom.window.performance.now()+300),$:id=>dom.window.document.getElementById(id)};
}

test('delayed polls join only their source frame and fighter in the same match', async t => {
  const poll = {object:42, index:0, entry:0, global_counter:100, update:'1', npad:0, style:1, flags:'0x6',
    physical:{buttons:'0x1', sticks:[0,0,0,0], triggers:[0,0], triggers_available:true}};
  const frames = rows.map((row, i) => ({...row, generation:i === 2 ? '8' : '7', global_counter:100+i,
    synchronized_inputs:i ? [poll, {...poll, update:'3'}, {...poll, global_counter:101}, {...poll, object:77}] : []}));
  const h = await setup(false, summary, frames);
  t.after(() => h.dom.window.close());
  await openFixture(h);
  const reports = () => h.$('players').querySelectorAll('details');
  assert.equal(reports().length, 1);
  assert.match(reports()[0].textContent, /Input tick 100/);
  h.$('next').click(); await h.flush();
  assert.equal(reports().length, 0);
  assert.match(h.$('controller').textContent, /Source tick 100/);
});

test('HUD scopes game input to the observed slot and preserves high controller bits', async t => {
  const input = {source:'native', provenance:'game_consumed_input', object:42, update:'1'};
  const sample = {...rows[0], queries:[
    {...input,name:'effective_stick_x',value:0}, {...input,name:'effective_stick_y',value:1},
    {...input,name:'effective_button_on',button_name:'jump',value:true},
    {...input,object:99,name:'effective_button_on',button_name:'attack',value:true},
  ], controllers:[{index:3,provenance:'local_mapper_packet',physical:{buttons:'0x8000000000000001'},
    mapped:{buttons:'0x0',sticks:[64,0,0,0]}}]};
  const h = await setup(false, summary, [sample,...rows.slice(1)]); t.after(()=>h.dom.window.close());
  await openFixture(h);
  const hud = h.$('players');
  assert.equal(hud.querySelector('.thumb').getAttribute('cy'), '-14');
  assert.equal(hud.querySelectorAll('.thumb').length, 1);
  assert.match(hud.querySelector('.pressed').textContent, /jump/);
  assert.doesNotMatch(hud.textContent, /attack|Bit 63/);
  assert.match(h.$('controller').textContent, /Bit 63/);
  assert.equal(h.$('controller').querySelector('.thumb').getAttribute('cx'), '7');
  h.$('next').click(); await h.flush();
  assert.equal(hud.querySelector('.pressed'), null);
});

test('pins follow playback while frozen, and Show all restores unfiltered JSON', async t => {
  const h = await setup(); t.after(()=>h.dom.window.close());
  await openFixture(h);
  h.$('raw-search').value = 'damage'; h.$('pin-field').click(); h.$('hold-raw').click();
  h.$('native-reads').open = false;
  h.$('next').click(); await h.flush();
  assert.match(h.$('watch').textContent, /damage: 10/);
  assert.match(h.$('raw').textContent, /damage: 0/);
  h.$('all-data').click();
  assert.equal(JSON.parse(h.$('raw').textContent).fighters[0].damage, 10);
  assert.ok(h.$('native-reads').open);
  h.$('watch').querySelector('button').click();
  assert.equal(h.$('watch').children.length, 0);
});

test('marker seeks by sample, zoom follows boundaries, and chart resets on backtracking', async t => {
  const h = await setup(); t.after(()=>h.dom.window.close());
  let chart;
  h.dom.window.Chart = class { constructor(_, config) { chart = this; this.data = config.data; } update() {} destroy() {} };
  await openFixture(h);
  h.$('markers').querySelector('button').click(); await h.flush();
  h.$('zoom').value = '5'; h.$('zoom').onchange();
  assert.equal(h.$('seek').min, '200000'); assert.equal(h.$('seek').max, '300000');
  h.$('trend-metric').onchange();
  assert.deepEqual(Array.from(chart.data.datasets[0].data,p=>p.y), [0,10]);
  h.$('last').click(); await h.flush();
  assert.equal(h.$('seek').max, '500000'); assert.equal(h.$('markers').children.length, 0);
  h.$('first').click(); await h.flush(); h.$('trend-metric').onchange();
  assert.equal(chart.data.datasets[0].data.length, 1);
  assert.equal(h.$('seek').min, '0');
});

test('capture losses prevent trails, smoothing and inferred damage sparks',async t=>{
  const logRows=rows.map((row,index)=>({...row,time_us:index*16000,stage:0,losses:index===1?[{reason:2,name:'Invalid observation'}]:[],fighters:row.fighters.map(f=>({...f,situation:0,kind:0,stocks:'3'}))}));
  const h=await setup(false,summary,logRows);t.after(()=>h.dom.window.close());
  h.$('library').value='abc';h.$('library').dispatchEvent(new h.dom.window.Event('change'));await h.flush();
  h.$('next').click();await h.flush();
  h.dom.window.__paintCalls.length=0;h.dom.window.__battleTestEval('renderArena(currentRow)');
  assert.ok(!h.dom.window.__paintCalls.some(call=>['inferred-damage-spark','observed-trail'].includes(call.a['data-cue'])));
  assert.equal(h.dom.window.__battleTestEval('continuousSamples(records[0],records[1])'),false);
});

test('library selection decodes safely, seeks events, steps and plays',async t=>{
  const h=await setup();t.after(()=>h.dom.window.close());
  h.$('library').value='abc';h.$('library').dispatchEvent(new h.dom.window.Event('change'));await h.flush();
  assert.match(h.$('summary').textContent,/Samples: 3/);assert.match(h.$('fighters').textContent,/<unsafe>/);
  assert.equal(h.$('fighters').querySelector('unsafe'),null);assert.match(h.$('warnings').textContent,/inputs were not recorded/);
  h.$('events').querySelector('button').click();await h.flush();assert.match(h.$('sample-stats').textContent,/Sample: 2\/3/);
  h.$('previous').click();await h.flush();assert.match(h.$('sample-stats').textContent,/Sample: 1\/3/);
  h.$('next').click();await h.flush();assert.match(h.$('sample-stats').textContent,/Sample: 2\/3/);
  h.$('play').click();h.tick();assert.match(h.$('sample-stats').textContent,/Sample: 3\/3/);assert.equal(h.$('play').textContent,'Play');
  h.$('export-raw').click();await h.flush();assert.ok(h.downloads.includes('battle-abc.bin'));
  h.$('export-json').click();await h.flush();assert.ok(h.downloads.includes('battle-abc.json'));
  assert.ok(h.calls.every(call=>call.options.headers['X-Workbench-Token']==='test-token'));
});

test('captured-state and recording checksums are visible without claiming engine replay',async t=>{
  const digest='a'.repeat(64);
  const h=await setup(false,{...summary,recording_sha256:digest,checksum_scope:'captured-state-v1; excludes unobserved state'},rows.map(row=>({...row,captured_state_sha256:digest})));
  t.after(()=>h.dom.window.close());
  h.$('library').value='abc';h.$('library').dispatchEvent(new h.dom.window.Event('change'));await h.flush();
  assert.match(h.$('summary').textContent,/Recording SHA-256: a{64}/);
  assert.match(h.$('summary').textContent,/excludes unobserved state/);
  assert.match(h.$('sample-checksum').textContent,/Captured-state SHA-256 a{64}/);
});

test('match outcome distinguishes authoritative ties from interrupted unknown results',async t=>{
  const tied=await setup(false,{...summary,version:8,winner_entries:[0,2]});t.after(()=>tied.dom.window.close());
  tied.$('library').value='abc';tied.$('library').dispatchEvent(new tied.dom.window.Event('change'));await tied.flush();
  assert.match(tied.$('match-result').textContent,/Recorded tie/);
  assert.match(tied.$('match-result').textContent,/0, 2/);
  assert.match(tied.$('match-result').textContent,/not fighter object IDs/);
  const unknown=await setup(false,{...summary,finish:'Interrupted',winner_entries:null});t.after(()=>unknown.dom.window.close());
  unknown.$('library').value='abc';unknown.$('library').dispatchEvent(new unknown.dom.window.Event('change'));await unknown.flush();
  assert.match(unknown.$('match-result').textContent,/Match outcome unavailable/);
  assert.match(unknown.$('match-result').textContent,/Interrupted/);
  assert.ok(!unknown.$('match-result').classList.contains('confirmed'));
});

test('sample cards preserve zero and unavailable values while map layers are hidden',async t=>{
  const logRows=rows.map(row=>({...row,fighters:row.fighters.map(f=>({...f,situation:0,damage:0,stocks:'0',shield:[0,50]}))}));
  const h=await setup(false,summary,logRows);t.after(()=>h.dom.window.close());
  h.$('library').value='abc';h.$('library').dispatchEvent(new h.dom.window.Event('change'));await h.flush();
  assert.match(h.$('sample-stats').textContent,/Sample: 1\/3/);
  assert.match(h.$('sample-stats').textContent,/Stage: unavailable/);
  const cards=h.$('fighters').textContent;
  assert.match(cards,/Damage: 0.0%/);assert.match(cards,/Stocks: 0/);
  h.$('show-fighters').checked=false;h.$('show-fighters').dispatchEvent(new h.dom.window.Event('change'));
  assert.equal(h.$('fighters').textContent,cards);
  const checkbox=h.$('fighter-filters').querySelector('input');checkbox.checked=false;checkbox.dispatchEvent(new h.dom.window.Event('change'));
  assert.equal(h.$('fighters').textContent,cards);
});

test('clearing or failing a recording removes stale winner, telemetry and canvas',async t=>{
  const h=await setup(false,{...summary,winner_entries:[0]});t.after(()=>h.dom.window.close());
  h.$('library').value='abc';h.$('library').dispatchEvent(new h.dom.window.Event('change'));await h.flush();
  assert.ok(h.$('match-result').classList.contains('confirmed'));
  h.$('library').value='';h.$('library').dispatchEvent(new h.dom.window.Event('change'));await h.flush();
  assert.equal(h.$('sample-stats').textContent,'No sample');
  assert.equal(h.$('seek').value,'0');assert.equal(h.$('seek').max,'0');
  assert.ok(!h.$('match-result').classList.contains('confirmed'));
  assert.doesNotMatch(h.$('match-result').textContent,/Recorded winner/);
  h.dom.window.fetch=async()=>{throw new Error('Broken recording');};
  h.$('library').value='abc';h.$('library').dispatchEvent(new h.dom.window.Event('change'));await h.flush();
  assert.match(h.$('status').textContent,/Broken recording/);
  assert.equal(h.$('export-json').disabled,true);
  assert.equal(h.$('fighters').children.length,0);
});

test('query table updates typed readings and raw precision on sample navigation',async t=>{
  const logRows=rows.map(row=>({...row,queries:[{name:'flag',query:5,source:'native',value_type:'bool',value:row.index===0?false:true,raw_value:'18446744073709551615',args:['0'],time_us:'0',object:42,update:'0'}]}));
  const h=await setup(false,summary,logRows);h.$('native-reads').open = true; t.after(()=>h.dom.window.close());
  h.$('library').value='abc';h.$('library').dispatchEvent(new h.dom.window.Event('change'));await h.flush();
  assert.equal(h.$('queries').querySelectorAll('tbody tr').length,1);
  assert.match(h.$('queries').textContent,/Typed value \(bool\): false/);
  assert.match(h.$('queries').textContent,/18446744073709551615/);
  h.$('next').click();await h.flush();
  assert.match(h.$('queries').textContent,/Typed value \(bool\): true/);
  assert.equal(h.$('queries').querySelectorAll('tbody tr').length,1);
});

test('failed non-JSON requests retain actionable HTTP context',async t=>{
  const h=await setup();t.after(()=>h.dom.window.close());
  h.dom.window.fetch=async()=>({ok:false,status:503,json:async()=>{throw new SyntaxError('Unexpected token');}});
  h.$('library').value='abc';h.$('library').dispatchEvent(new h.dom.window.Event('change'));await h.flush();
  assert.match(h.$('status').textContent,/HTTP 503/);
  assert.equal(h.$('export-json').disabled,true);
});

test('unknown capture-loss timestamps are never displayed as zero seconds',async t=>{
  const h=await setup();t.after(()=>h.dom.window.close());
  h.dom.window.__battleTestEval('renderEvents({event_total:1,event_start:0,events:[{index:0,time_us:null,text:"Unknown loss range"}]})');
  assert.match(h.$('events').textContent,/Time unavailable/);
  assert.doesNotMatch(h.$('events').textContent,/0.000s/);
});

test('library polling shows new archives without changing the loaded recording',async t=>{
  const h=await setup();t.after(()=>h.dom.window.close());
  h.$('library').value='abc';h.$('library').dispatchEvent(new h.dom.window.Event('change'));await h.flush();
  const raw=h.$('raw').textContent;
  h.dom.window.fetch=async()=>({ok:true,json:async()=>({logs:[{id:'new',bytes:512}]})});
  Object.defineProperty(h.dom.window.document, "hidden", {value: false});
  h.poll();await h.flush();
  assert.equal(h.$('library').value,'abc');
  assert.ok([...h.$('library').options].some(option=>option.value==='new'));
  assert.equal(h.$('raw').textContent,raw);
});

test('local import accepts single parts and rejects files above the streamed match limit',async t=>{
  const h=await setup();t.after(()=>h.dom.window.close());
  let size=19*1024*1024;
  Object.defineProperty(h.$('import'),'files',{get:()=>[{size,slice(){return this;}}]});
  h.dom.window.FileReader=class {readAsDataURL(){this.result='data:application/octet-stream;base64,AAAA';this.onload();}};
  h.$('import').dispatchEvent(new h.dom.window.Event('change'));await h.flush();await h.flush();
  assert.ok(h.calls.some(call=>call.url==='/api/battle'&&JSON.parse(call.options.body).operation==='import'));
  const before=h.calls.length;size=4*1024**3+1;
  h.$('import').dispatchEvent(new h.dom.window.Event('change'));await h.flush();
  assert.equal(h.calls.length,before);assert.match(h.$('status').textContent,/4 GiB/);
});

test('local library has no FTP retrieval controls',async t=>{
  const h=await setup(true);t.after(()=>h.dom.window.close());
  assert.equal(h.$('remote-list'),null);assert.equal(h.$('download'),null);
  assert.equal(h.$('library').options.length,2);assert.equal(h.calls.some(call=>call.url==='/api/battle'),false);
});

test('current recording coverage, objects, contacts and lifecycle placeholders are visible',async t=>{
  const current = {...summary,version:3,winner_entries:[2,7],coverage:{mean_interval_us:16667,p95_interval_us:17000,max_interval_us:20000,update_holes:'2',missing_fighter_observations:1,unique_objects:1,object_samples:3,surface_samples:3}};
  const enriched = rows.map(row=>({...row,interval_us:16667,update_gap:'2',objects:[{id:268435457,kind:19,owner:'42',status:4,position:[1,2,3],velocity:[-4,5],active_attacks:3}],fighters:row.fighters.map(f=>({...f,situation:-1,battle:{entry:2,z:0,scale:1,motion_end:45,cancel_enabled:true,infliction_hit:false,active_attacks:1,capture_targets:[null,99],dead_area:0},surfaces:[{side:'down',position:[12,30],normal:[0,1],material:'77'}]}))}));
  const h=await setup(false,current,enriched);t.after(()=>h.dom.window.close());
  h.$('library').value='abc';h.$('library').dispatchEvent(new h.dom.window.Event('change'));await h.flush();
  assert.match(h.$('summary').textContent,/Format: 3/);
  assert.match(h.$('summary').textContent,/Update holes: 2/);
  assert.match(h.$('summary').textContent,/2, 7/);
  assert.match(h.$('objects').textContent,/Object 268435457 · kind 19 · owner 42.*attack mask 0x3/);
  assert.match(h.$('fighters').textContent,/Surface down/);
  assert.match(h.$('fighters').textContent,/Lifecycle packet/);
  assert.ok(h.draws.some(call=>call.method==='ellipse' && call.args[2]===6 && call.args[3]===4));
  assert.ok(h.draws.some(call=>call.method==='arc' && call.args[2]===4));
  assert.match(h.$('clock').textContent,/Interval 16.67 ms/);
});

test('playback jumps, keyboard navigation and visibility preserve recorded data',async t=>{
  const h=await setup();t.after(()=>h.dom.window.close());
  h.$('library').value='abc';h.$('library').dispatchEvent(new h.dom.window.Event('change'));await h.flush();
  assert.equal(h.$('previous').disabled,true);
  h.dom.window.document.body.dispatchEvent(new h.dom.window.KeyboardEvent('keydown',{key:'End',bubbles:true}));await h.flush();
  assert.match(h.$('sample-stats').textContent,/Sample: 3\/3/);assert.equal(h.$('next').disabled,true);
  h.$('jump-time').value='0.25';h.$('jump').click();await h.flush();
  assert.match(h.$('sample-stats').textContent,/Sample: 2\/3/);
  h.$('jump-time').dispatchEvent(new h.dom.window.KeyboardEvent('keydown',{key:'Home',bubbles:true}));await h.flush();
  assert.match(h.$('sample-stats').textContent,/Sample: 2\/3/);
  h.$('jump-time').value='1';h.$('jump').click();assert.match(h.$('status').textContent,/within the recording/);
  const raw=h.$('raw').textContent;
  h.$('show-fighters').checked=false;h.$('show-fighters').dispatchEvent(new h.dom.window.Event('change'));
  assert.equal(h.$('arena').querySelectorAll('circle').length,0);assert.equal(h.$('raw').textContent,raw);
  h.$('show-fighters').checked=true;h.$('show-fighters').dispatchEvent(new h.dom.window.Event('change'));
  const fighter=h.$('fighter-filters').querySelector('input');fighter.checked=false;fighter.dispatchEvent(new h.dom.window.Event('change'));
  assert.equal(h.$('arena').querySelectorAll('circle').length,0);
  h.$('first').click();await h.flush();assert.match(h.$('sample-stats').textContent,/Sample: 1\/3/);
});

test('complete JSON export includes analysis events regardless of selected filter',async t=>{
  const h=await setup();t.after(()=>h.dom.window.close());
  h.$('library').value='abc';h.$('library').dispatchEvent(new h.dom.window.Event('change'));await h.flush();
  h.$('event-type').value='stock';h.$('export-json').click();await h.flush();await h.flush();
  const blob=h.downloads.find(item=>item instanceof h.dom.window.Blob);
  const text=await new Promise((resolve,reject)=>{const reader=new h.dom.window.FileReader();reader.onload=()=>resolve(reader.result);reader.onerror=reject;reader.readAsText(blob);});
  const exported=JSON.parse(text);
  assert.equal(exported.records.length,3);assert.equal(exported.events.length,1);
  assert.equal(exported.events[0].type,'damage');
  assert.ok(h.calls.some(call=>call.url.includes('event_type=all')));
});

test('native fighter and controller details preserve optional zeros and absent channels',async t=>{
  const nativeRows=rows.map(row=>({...row,local:42,input:{controller:0,physical:{buttons:'0x8000000000000001',sticks:[0,1,-1,0],triggers:[0,0.5]}},fighters:row.fighters.map(f=>({...f,team:'18446744073709551615',previous_status:9,situation:0,rate:0,captured:false,capture_links:[false,true],ground_contact:3,transitions:16,hitstop:'0',reaction:0,shield_stun:0,hit_status:0,stopped:true,damage_stop:true,battle:{entry:0,z:0,scale:1,motion_end:45,cancel_enabled:false,passable_ground:true,infliction_hit:false,active_attacks:0,capture_targets:[null,null],dead_area:0}}))}));
  const h=await setup(false,summary,nativeRows);t.after(()=>h.dom.window.close());
  h.$('library').value='abc';h.$('library').dispatchEvent(new h.dom.window.Event('change'));await h.flush();
  const text=h.$('fighters').textContent;
  for(const value of ['Previous action: 9','Team: 18446744073709551615','Playback rate: 0','Captured: false','Capture links: false, true','Ground mask: 3','Transition mask: 16','Hitstop: 0','Reaction: 0','Shield stun: 0','Hit status: 0','Passable floor: true','Stopped: true','Damage stop: true'])assert.ok(text.includes(value),value);
  assert.match(h.$('controller').textContent,/Controller 0 · local fighter ID 42/);
  assert.match(h.$('controller').textContent,/buttons 0x8000000000000001/);
  assert.match(h.$('controller').textContent,/Mapped: not recorded in this sample/);
  h.$('library').value='';h.$('library').dispatchEvent(new h.dom.window.Event('change'));await h.flush();
  assert.equal(h.$('controller').textContent,'No sample');
  assert.equal(h.$('events-next').disabled,true);assert.equal(h.$('event-page').textContent,'0 events');
});

test('lifecycle placeholders are not presented as observed combat data',async t=>{
  const lifecycleRows=rows.map(row=>({...row,fighters:row.fighters.map(f=>({...f,situation:-1,stocks:'2',shield:[0,0],rate:0,battle:{entry:0,z:0,scale:0,motion_end:0,cancel_enabled:false,infliction_hit:false,active_attacks:0,capture_targets:[null,null],dead_area:0}}))}));
  const h=await setup(false,summary,lifecycleRows);t.after(()=>h.dom.window.close());
  h.$('library').value='abc';h.$('library').dispatchEvent(new h.dom.window.Event('change'));await h.flush();
  assert.match(h.$('fighters').textContent,/Lifecycle packet/);assert.match(h.$('fighters').textContent,/Stocks: 2/);
  assert.doesNotMatch(h.$('fighters').textContent,/0\.0%|Position 0|Shield 0|scale 0|Not stopped/);
  assert.equal(h.$('arena').querySelectorAll('circle').length,0);
  assert.match(h.$('controller').textContent,/not recorded in this sample/);
});

function availableReadFixture() {
  const logSummary={...summary,version:4,input_recorded:true,coverage:{query_observations:9,controller_observations:3,capture_records:3,query_dropped:0,controller_dropped:2,unavailable_queries:4,omitted_queries:'18446744073709551615',omitted_controllers:'0',omitted_unavailable_queries:'4',omission_counts_saturated:true}};
  const logRows=rows.map(row=>({...row,queries:[
    {object:0,update:'18446744073709551615',time_us:'0',query:20,name:'<work_float>',value_type:'f32',source:'native',raw_value:'1080033280',value:3.5,args:['18446744073709551615','0','0','0','0'],arguments:{work_id:55}},
    {object:42,update:'0',time_us:'0',query:1,name:'zero_read',value_type:'u64',source:'native',raw_value:'0',value:'0',args:['0','0','0','0','0']},
    {object:42,update:'0',time_us:'0',query:2,name:'false_read',value_type:'bool',source:'native',raw_value:'0',value:false,args:['0','0','0','0','0']},
  ],controllers:[{index:0,object:0,update:'18446744073709551615',time_us:'0',verified_current:false,physical:{buttons:'0x8000000000000001',sticks:[0,1,-1,0],triggers:[0,0.5],triggers_available:true},mapped:{buttons:'0x0',sticks:[0,0,0,0],triggers:null,triggers_available:false}}],capture_coverage:{scope:0,query_dropped:0,controller_dropped:2,unavailable_queries:4}}));
  return {logSummary,logRows};
}

for(const version of [1,2])test(`v${version} samples retain legacy rendering without available-read data`,async t=>{
  const h=await setup(false,{...summary,version,coverage:{query_observations:0}},rows);h.$('native-reads').open = true; t.after(()=>h.dom.window.close());
  h.$('library').value='abc';h.$('library').dispatchEvent(new h.dom.window.Event('change'));await h.flush();
  assert.match(h.$('fighters').textContent,/<unsafe>/);
  assert.match(h.$('queries').textContent,/No available queries recorded/);
  assert.match(h.$('capture-coverage').textContent,/counts were not recorded/);
  assert.match(h.$('controller').textContent,/not recorded in this sample/);
  assert.doesNotMatch(h.$('summary').textContent,/Available query observations/);
});

test('current recordings display decoded native arguments alongside raw bits', async t => {
  const {logSummary,logRows}=availableReadFixture();
  const h=await setup(false,{...logSummary,version:9},logRows);
  h.$('native-reads').open = true; t.after(()=>h.dom.window.close());
  await openFixture(h);
  assert.match(h.$('queries').textContent,/work_id · 55/);
  assert.match(h.$('queries').textContent,/Raw argument bits.*18446744073709551615/);
});

test('extended observations label command evidence and transition masks separately', async t => {
  const {logSummary, logRows} = availableReadFixture();
  logRows[0].queries = [
    {query: 252, name: 'attack_command_source', provenance: 'attack_command', arguments: {sequence: '2', tick: 0}},
    {query: 201, name: 'transition_mask', enabled_terms: ['cont_dash', 'cont_special_s']},
    {query: 203, name: 'input_previous_buttons', provenance: 'game_consumed_input'}
  ];
  const h = await setup(false, logSummary, logRows);
  h.$('native-reads').open = true; t.after(() => h.dom.window.close());
  h.$('library').value = 'abc';
  h.$('library').dispatchEvent(new h.dom.window.Event('change'));
  await h.flush();
  const text = h.$('queries').textContent;
  for (const value of ['ATTACK script call', 'Contact and target are unconfirmed', 'tick · 0',
                       'cont_dash, cont_special_s', 'Physical origin is unverified'])
    assert.ok(text.includes(value), value);
});

test('v4 available reads show typed values, raw precision, provenance and scoped coverage safely',async t=>{
  const {logSummary,logRows}=availableReadFixture();
  const h=await setup(false,logSummary,logRows);h.$('native-reads').open = true; t.after(()=>h.dom.window.close());
  h.$('library').value='abc';h.$('library').dispatchEvent(new h.dom.window.Event('change'));await h.flush();
  const text=h.$('queries').textContent;
  for(const value of ['<work_float>','query 20','source native','timestamp 0 µs','object 0','update 18446744073709551615','Typed value (f32): 3.5','Typed value (u64): 0','Typed value (bool): false','Raw argument bits (u64, no inferred semantics): 18446744073709551615, 0, 0, 0, 0'])assert.ok(text.includes(value),value);
  assert.equal(h.$('queries').querySelector('work_float'),null);
  assert.doesNotMatch(text,/work_id/);
  assert.match(h.$('controller').textContent,/Controller 0 · timestamp 0 µs · object 0 · update 18446744073709551615 · verified-current false/);
  assert.match(h.$('controller').textContent,/Physical: buttons 0x8000000000000001 · sticks 0, 1, -1, 0 · triggers 0, 0.5/);
  assert.match(h.$('controller').textContent,/Mapped: buttons 0x0 · sticks 0, 0, 0, 0 · triggers unavailable/);
  assert.match(h.$('capture-coverage').textContent,/Capture scope mask: 0 · query drops: 0 · controller drops: 2 · unavailable queries: 4/);
  for(const value of ['Available query observations: 9','Controller observations: 3','Retained-sample query drops: 0','Header omitted queries: 18446744073709551615','Omission counts saturated: true'])assert.ok(h.$('summary').textContent.includes(value),value);
  assert.match(h.dom.window.document.body.textContent,/Geometry and platform passthrough remain unknown/);
  h.$('library').value='';h.$('library').dispatchEvent(new h.dom.window.Event('change'));await h.flush();
  assert.equal(h.$('queries').textContent,'No sample');assert.equal(h.$('capture-coverage').textContent,'No sample');
});

test('v4 observed controllers override missing header flag and scope labels retain unknown bits',async t=>{
  const {logSummary,logRows}=availableReadFixture();logSummary.input_recorded=false;
  logRows[0].capture_coverage.scope=15;logRows[1].controllers=[];
  const h=await setup(false,logSummary,logRows);t.after(()=>h.dom.window.close());
  h.$('library').value='abc';h.$('library').dispatchEvent(new h.dom.window.Event('change'));await h.flush();
  assert.doesNotMatch(h.$('warnings').textContent,/Controller inputs were not recorded/);
  assert.match(h.$('capture-coverage').textContent,/Declared scopes: scalar leases, controller callbacks, bounded objects, unknown bits present/);
  h.$('next').click();await h.flush();
  assert.match(h.$('controller').textContent,/not recorded in this sample/);
  assert.match(h.$('capture-coverage').textContent,/Declared scopes: no declared scopes/);
});

test('v4 missing values and coverage remain unavailable, not fabricated zeros',async t=>{
  const {logSummary,logRows}=availableReadFixture();
  logRows[0].queries[0].value=null;logRows[0].queries[0].raw_value='18446744073709551615';
  logRows[0].controllers[0].verified_current=null;logRows[0].controllers[0].physical=null;
  logRows[0].capture_coverage=null;logRows[1].queries=[];logRows[1].controllers=[];
  const h=await setup(false,logSummary,logRows);h.$('native-reads').open = true; t.after(()=>h.dom.window.close());
  h.$('library').value='abc';h.$('library').dispatchEvent(new h.dom.window.Event('change'));await h.flush();
  assert.match(h.$('queries').querySelector('.query-value').textContent,/Typed value \(f32\): unavailable/);
  assert.match(h.$('queries').textContent,/raw value bits 18446744073709551615/);
  assert.match(h.$('controller').textContent,/verified-current unavailable/);
  assert.match(h.$('controller').textContent,/Physical: not recorded in this sample/);
  assert.match(h.$('capture-coverage').textContent,/counts were not recorded/);
  h.$('next').click();await h.flush();
  assert.match(h.$('queries').textContent,/absence is not a zero or false result/);
  assert.match(h.$('controller').textContent,/not recorded in this sample/);
});

test('complete v4 JSON export preserves all reads, coverage and 64-bit strings',async t=>{
  const {logSummary,logRows}=availableReadFixture();
  const h=await setup(false,logSummary,logRows);t.after(()=>h.dom.window.close());
  h.$('library').value='abc';h.$('library').dispatchEvent(new h.dom.window.Event('change'));await h.flush();
  h.$('next').click();await h.flush();h.$('event-type').value='stock';
  h.$('export-json').click();await h.flush();await h.flush();
  const blob=h.downloads.find(item=>item instanceof h.dom.window.Blob);
  const text=await new Promise((resolve,reject)=>{const reader=new h.dom.window.FileReader();reader.onload=()=>resolve(reader.result);reader.onerror=reject;reader.readAsText(blob);});
  const exported=JSON.parse(text);
  assert.deepEqual(exported.records,logRows);assert.deepEqual(exported.summary,logSummary);
  assert.equal(exported.records[0].queries[0].args[0],'18446744073709551615');
  assert.equal(exported.records[0].controllers[0].mapped.triggers,null);
  assert.equal(exported.events[0].type,'damage');
});

test('failed restart from the final sample does not retry recursively',async t=>{
  const h=await setup();t.after(()=>h.dom.window.close());
  h.$('library').value='abc';h.$('library').dispatchEvent(new h.dom.window.Event('change'));await h.flush();
  h.$('last').click();await h.flush();
  let attempts=0;
  h.dom.window.fetch=async()=>{attempts++;throw new Error('Recording unavailable');};
  h.$('play').click();await h.flush();
  assert.equal(attempts,1);assert.equal(h.$('play').textContent,'Play');
  assert.match(h.$('status').textContent,/Recording unavailable/);
});

test('surface layer remains visible independently of fighter markers',async t=>{
  const contactRows=rows.map(row=>({...row,fighters:row.fighters.map(f=>({...f,situation:0,surfaces:[{side:'down',position:[0,0],normal:[0,1],material:'0'}]}))}));
  const h=await setup(false,summary,contactRows);t.after(()=>h.dom.window.close());
  h.$('library').value='abc';h.$('library').dispatchEvent(new h.dom.window.Event('change'));await h.flush();
  h.draws.length=0;
  h.$('show-fighters').checked=false;h.$('show-fighters').dispatchEvent(new h.dom.window.Event('change'));
  assert.equal(h.draws.filter(call=>call.method==='arc' && call.args[2]===4).length,1);
  h.draws.length=0;
  h.$('show-surfaces').checked=false;h.$('show-surfaces').dispatchEvent(new h.dom.window.Event('change'));
  assert.equal(h.draws.filter(call=>call.method==='arc' && call.args[2]===4).length,0);
});

test('native stages, motion interpolation and proportional camera preserve telemetry', async t=>{
  const h=await setup();t.after(()=>h.dom.window.close());
  const canvas=h.dom.window.BattleCanvas;
  assert.equal(canvas.stageInfo(35).name,'Jungle Japes');
  assert.equal(canvas.stageInfo(40).name,'Great Bay');
  assert.equal(canvas.stageInfo(40).form,'battlefield');
  assert.equal(canvas.stageInfo(311).name,'ShamFight');
  assert.equal(canvas.stageInfo(null).name,'Unknown stage');
  assert.equal(canvas.stageInfo(269).name,'WuhuIsland');
  assert.equal(canvas.pose({status:116,frame:0,situation:2},0).sy>1,true);
  assert.equal(canvas.pose({status:116,frame:0,situation:1},0).attack,false);
  const c=canvas.camera([{x:-90,y:12},{x:90,y:12}]);
  assert.ok(Math.abs((c.x(10)-c.x(0))-(c.y(0)-c.y(10)))<1e-8);
  const before={x:0,y:2,frame:4,motion:'jab',status:1}, after={...before,x:20,y:8,frame:12};
  assert.equal(canvas.interpolateFighter(before,after,0.5).frame,8);
  assert.equal(before.frame,4);
  for(const changed of [{motion:'other'},{frame:1},{stopped:true},{status:2}]) {
    const a={...before,...(changed.stopped ? changed : {})};
    assert.equal(canvas.interpolateFighter(a,{...after,...changed},0.5).frame,4);
  }
  const hit={status_name:'AttackHi3',frame:8,battle:{motion_end:30}};
  assert.notEqual(canvas.pose(hit,0).arm,canvas.pose({...hit,frame:20},0).arm);
  const hash=name=>{let crc=0xffffffff;for(const char of name){crc^=char.charCodeAt(0);for(let i=0;i<8;i++)crc=(crc>>>1)^((crc&1)?0xedb88320:0);}return '0x'+(BigInt(name.length)<<32n|BigInt((crc^0xffffffff)>>>0)).toString(16);};
  const air={status_name:'Attack Air',frame:15,battle:{motion_end:30}};
  assert.notEqual(canvas.pose({...air,motion:hash('attack_air_hi')},0).arm,canvas.pose({...air,motion:hash('attack_air_lw')},0).arm);
  assert.equal(canvas.pose({...hit,stopped:true},0).arm,canvas.pose({...hit,stopped:true},100).arm);
});

test('canvas stage associations override automatic IDs and paint observed damage across samples',async t=>{
  const logRows=choreographyRows();
  logRows.forEach(row=>row.stage=35);
  const h=await setup(false,{...summary,duration_us:200000},logRows);t.after(()=>h.dom.window.close());
  await openFixture(h);
  assert.match(h.dom.window.__battleTestEval('recordedStageArt(currentRow)'),/JungleJapes/);
  h.dom.window.localStorage.setItem('battle-stage:35','/ui/smash-ultimate-assets/stages/BattlefieldIconSSBU.png');
  assert.match(h.dom.window.__battleTestEval('recordedStageArt(currentRow)'),/Battlefield/);
  h.draws.length=0;
  h.dom.window.__battleTestEval('renderArena(records[2],150000);');
  assert.ok(h.draws.some(call=>call.method==='fillRect'));
  assert.ok(h.draws.some(call=>call.method==='ellipse'));
  assert.ok(h.draws.every(call=>call.args.filter(arg=>typeof arg==='number').every(Number.isFinite)));
});

test('local fighter portraits and selected stage backdrops render with fallback',async t=>{
  const visualRows=rows.map(row=>({...row,fighters:row.fighters.map(f=>({...f,kind:6,situation:0}))}));
  const h=await setup(false,summary,visualRows);t.after(()=>h.dom.window.close());
  h.$('library').value='abc';h.$('library').dispatchEvent(new h.dom.window.Event('change'));await h.flush();
  assert.match(h.$('asset-status').textContent,/individually editable character definitions/);
  assert.ok(h.draws.some(call=>call.method==='ellipse'));
  h.$('stage-art').selectedIndex=1;h.$('stage-art').dispatchEvent(new h.dom.window.Event('change'));
  assert.match(h.dom.window.__battleTestEval('recordedStageArt(currentRow)'),/BattlefieldIconSSBU.png$/);
  h.dom.window.__battleTestEval('imageAssets.get(recordedStageArt(currentRow)).onerror();');
  assert.equal(h.dom.window.__battleTestEval('cachedImage(recordedStageArt(currentRow))'),null);
  h.$('show-fighters').checked=false;h.$('show-fighters').dispatchEvent(new h.dom.window.Event('change'));
  assert.match(h.$('status').textContent,/Loaded 3 samples/);
});

test('v5 losses retain unknown ranges, evidence values and export data', async t => {
  const loss = {reason: 1, name: 'callback contention', domain: 1, count: '2', generation: '7', from_update: '1', to_update: '2', from_time_us: null, to_time_us: null, count_lower_bound: true, queries: 0, controllers: 0};
  const enriched = rows.map(row => ({...row, losses: [loss], queries: [{query: 38, name: 'reserved_launch_x', value_type: 'f32', value: -3.5, raw_value: '3227516928', args: ['55','0','0','0','0'], object: 42, update: row.update, time_us: String(row.time_us), source: 'native'}]}));
  const current = {...summary, version: 5, coverage: {loss_observations: 3, loss_reasons: 1, loss_domains: 1, loss_details_incomplete: true}};
  const h = await setup(false, current, enriched);h.$('native-reads').open = true; t.after(() => h.dom.window.close());
  h.$('library').value = 'abc';h.$('library').dispatchEvent(new h.dom.window.Event('change'));await h.flush();
  assert.match(h.$('losses').textContent, /callback contention/);
  assert.match(h.$('losses').textContent, /lower bound/);
  assert.match(h.$('losses').textContent, /unavailable–unavailable/);
  assert.doesNotMatch(h.$('losses').textContent, /null/);
  assert.match(h.$('queries').textContent, /reserved_launch_x/);
  assert.match(h.$('queries').textContent, /-3.5/);
  assert.match(h.$('summary').textContent, /Loss details incomplete: true/);
  assert.ok(Array.from(h.$('event-type').options).some(option => option.value === 'loss'));
  h.$('library').value = '';h.$('library').dispatchEvent(new h.dom.window.Event('change'));await h.flush();
  assert.equal(h.$('losses').textContent, 'No sample');
});


test('v8 local mapper packets expose unknown association and original read times', async t => {
  const captured = rows.map(row => ({...row, controllers: [{index: 7, object: 0, update: null,
    time_us: '5', mapped_time_us: '6', verified_current: false,
    provenance: 'local_mapper_packet', sample_association: 'unverified',
    physical: {buttons: '0x0', sticks: [0, 0, 0, 0], triggers: [0, 0]}, mapped: null}]}));
  const h = await setup(false, {...summary, version: 8}, captured);t.after(() => h.dom.window.close());
  h.$('library').value = 'abc';h.$('library').dispatchEvent(new h.dom.window.Event('change'));await h.flush();
  assert.match(h.$('controller').textContent, /fighter\/sample association unknown/);
  assert.match(h.$('controller').textContent, /physical timestamp 5 µs.*post-map timestamp 6 µs/);
  assert.match(h.$('controller').textContent, /not remote\/CPU physical input/);
  assert.doesNotMatch(h.$('controller').textContent, /update 0/);
});

test('v8 associated controller packets show their separate post-map timestamp', async t => {
  const {logSummary, logRows} = availableReadFixture();
  for (const row of logRows) row.controllers[0].mapped_time_us = String(row.time_us + 6);
  const h = await setup(false, {...logSummary, version: 8}, logRows);t.after(() => h.dom.window.close());
  h.$('library').value='abc';h.$('library').dispatchEvent(new h.dom.window.Event('change'));await h.flush();
  assert.match(h.$('controller').textContent, /timestamp 0 µs.*Post-map timestamp 6 µs/);
  h.$('next').click();await h.flush();
  assert.match(h.$('controller').textContent, /Post-map timestamp 250006 µs/);
});

test('v6 copied geometry retains availability provenance and bounded scope safely',async t=>{
  const logRows = rows.map(row=>({...row,geometry:[{kind:'attack',availability:'available',coordinate_space:'local',source:'already_read_native',object:42,update:row.update,time_us:String(row.time_us),args:['0','0'],values:{node:'<unsafe>',radius:0}},
    {kind:'cliff',availability:'absent',coordinate_space:'world',values:null}],geometry_coverage:{scope:'Already-read details only',dropped:2,deduplicated:3,unavailable:1}}));
  const h=await setup(false,{...summary,version:6},logRows);h.$('native-reads').open = true; t.after(()=>h.dom.window.close());
  h.$('library').value='abc';h.$('library').dispatchEvent(new h.dom.window.Event('change'));await h.flush();
  assert.match(h.$('queries').textContent,/attack geometry.*local coordinates/);
  assert.match(h.$('queries').textContent,/cliff geometry.*absent/);
  assert.match(h.$('queries').textContent,/deduplicated 3/);
  assert.match(h.$('queries').textContent,/Native detail unavailable/);
  assert.equal(h.$('queries').querySelector('unsafe'),null);
});

function choreographyRows() {
  return rows.map((row,index)=>({...row,time_us:index*100000,update_gap:'0',fighters:row.fighters.map(f=>({...f,kind:6,situation:0,stocks:'3',x:index*20,y:index*10,shield:[25,50],status_name:index===1?'Damage':'Guard',vx:3,vy:4,battle:{entry:0,z:0,scale:1,motion_end:45,cancel_enabled:false,infliction_hit:false,active_attacks:index===1?1:0,capture_targets:[null,null],dead_area:0}}))}));
}

async function openFixture(h) {
  h.$('library').value='abc';
  h.$('library').dispatchEvent(new h.dom.window.Event('change'));
  await h.flush();
}

test('arena smoothing moves only visual positions and pause restores the recorded sample',async t=>{
  const logRows=choreographyRows();
  const h=await setup(false,{...summary,duration_us:200000},logRows);t.after(()=>h.dom.window.close());
  await openFixture(h);
  const raw=h.$('raw').textContent;
  h.dom.window.__battleTestEval('playing = true; playOrigin = performance.now(); playTime = 0; tick(playOrigin + 50);');
  const visual=h.dom.window.__battleTestEval('BattleCanvas.interpolateFighter(records[0].fighters[0],records[1].fighters[0],0.5)');
  assert.equal(visual.x,10);
  assert.equal(visual.y,5);
  assert.ok(h.draws.some(call=>call.method==='translate'));
  assert.equal(h.$('raw').textContent,raw);
  assert.match(h.$('sample-stats').textContent,/Sample: 1\/3/);
  assert.match(h.$('fighters').textContent,/Position X, Y: 0.00, 0.00/);
  h.dom.window.__battleTestEval('pause();');
  assert.equal(h.dom.window.__battleTestEval('visualTime'),0);
  const smoothing=h.$('smooth-playback');
  if(smoothing) {
    smoothing.checked=false;
    h.dom.window.__battleTestEval('playing = true; renderArena(records[0], 50000, records[1]);');
    assert.equal(h.dom.window.__battleTestEval('records[0].fighters[0].x'),0);
  }
});

test('match framing preserves world scale while stage artwork covers the canvas',async t=>{
  const h=await setup();t.after(()=>h.dom.window.close());
  const c=h.dom.window.BattleCanvas;
  const view=c.camera([{x:-60,y:0,height:24},{x:60,y:0,height:24}],c.stageInfo(0));
  assert.ok(view.x(85)-view.x(-85)>550);
  assert.ok(view.y(0)>250 && view.y(0)<350);
  assert.ok(Math.abs((view.x(10)-view.x(0))-(view.y(0)-view.y(10)))<1e-8);
  const far=c.camera([{x:-200,y:-80,height:24},{x:180,y:120,height:24}],c.stageInfo(0));
  assert.ok(far.scale<view.scale);
  h.draws.length=0;
  const ctx=h.$('arena').getContext('2d');
  const thumbnail={naturalWidth:108,naturalHeight:90};
  c.drawStage(ctx,c.stageInfo(0),thumbnail,view.x,view.y);
  const image=h.draws.find(d=>d.method==='drawImage');
  const offset=h.draws.find(d=>d.method==='translate').args;
  for(const axis of [0,1]) {
    const start=offset[axis]+image.args[1+axis];
    assert.ok(start<=0 && start+image.args[3+axis]>=[800,450][axis]);
  }
  assert.ok(h.draws.some(d=>d.method==='clip'));
  assert.ok(Math.abs(image.args[3]/image.args[4]-108/90)<1e-8);
  assert.equal(c.viewport.width/c.viewport.height,16/9);
});

test('roster body rigs and native scale render consistently through recorded poses',async t=>{
  const h=await setup();t.after(()=>h.dom.window.close());
  const c=h.dom.window.BattleCanvas,ctx=h.$('arena').getContext('2d');
  assert.ok(c.fighterMetrics({kind:6}).height<c.fighterMetrics({kind:22}).height);
  assert.equal(c.fighterMetrics({kind:22,battle:{scale:2}}).height,2*c.fighterMetrics({kind:22}).height);
  assert.equal(c.appearance(37).rig,'quadruped');assert.equal(c.appearance(45).rig,'robot');
  for(let kind=0;kind<c.profiles.length;kind++) for(const status_name of ['Wait','Run','Jump','Attack Air','Guard','Damage','Cliff Wait']) {
    h.draws.length=0;c.drawFighter(ctx,{kind,status_name,frame:12,vx:2,facing:-1,battle:{scale:1,motion_end:30}},0,0,0);
    assert.ok(h.draws.length,`${kind} ${status_name}`);
    assert.ok(h.draws.every(d=>d.args.filter(a=>typeof a==='number').every(Number.isFinite)),`${kind} ${status_name}`);
  }
});

test('character-specific parts replace generic silhouettes without changing observations',async t=>{
  const h=await setup();t.after(()=>h.dom.window.close());
  const c=h.dom.window.BattleCanvas,ctx=h.$('arena').getContext('2d');
  const render=kind=>{h.draws.length=0;const f={kind,status_name:'Attack Air',frame:8,facing:1,battle:{scale:1,motion_end:30}};const original=JSON.stringify(f);c.drawFighter(ctx,f,0,0,0);assert.equal(JSON.stringify(f),original);return [...h.draws];};
  const samus=render(3);
  assert.ok(samus.some(d=>d.method==='ellipse' && Math.abs(d.args[0])===13 && d.args[2]===10));
  assert.ok(render(25).some(d=>d.method==='bezierCurveTo'));
  assert.ok(render(28).some(d=>d.method==='roundRect' && d.args[1]===-65));
  assert.ok(render(69).some(d=>d.method==='ellipse' && d.args[2]===22 && d.args[3]===24));
  const minmin=render(87);
  assert.ok(minmin.some(d=>d.method==='ellipse' && d.args[0]===41 && d.args[2]===9));
  assert.notEqual(c.appearance(17).hair,c.appearance(17).accent);
  assert.notEqual(c.appearance(85).pants,c.appearance(85).body);
  assert.notEqual(c.appearance(52).gloves,c.appearance(52).skin);
});

test('page seek keeps playback time instead of rewinding to the returned sample',async t=>{
  const h=await setup(false,{...summary,duration_us:200000},choreographyRows());t.after(()=>h.dom.window.close());
  await openFixture(h);
  h.dom.window.__battleTestEval('playing=true;');
  await h.dom.window.__battleTestEval('seek(50000,0,true)');
  assert.equal(h.dom.window.__battleTestEval('playTime'),50000);
  assert.equal(h.dom.window.__battleTestEval('records[0].time_us'),0);
});

test('telemetry continuity prevents smoothing, trails and damage inference across discontinuities',async t=>{
  const h=await setup(false,{...summary,duration_us:200000},choreographyRows());t.after(()=>h.dom.window.close());
  await openFixture(h);
  for(const mutation of [
    'b.time_us=250000', 'b.update_gap="1"', 'b.update="3"', 'b.index=2', 'b.stage=99',
    'b.fighters=[]', 'b.fighters[0].situation=-1', 'b.fighters[0].id=99',
    'b.fighters[0].kind=7', 'b.fighters[0].slot=1', 'b.fighters[0].battle.entry=2',
    'b.fighters[0].stocks="2"', 'b.fighters[0].status_name="Rebirth"',
    'b.fighters[0].x=null', 'b.fighters[0].x=100', 'b.fighters[0].hitstop="2"',
    'b.fighters[0].rate=0', 'b.fighters[0].damage_stop=true', 'b.is_frame=false',
    'a.global_counter=0; b.global_counter=2', 'b.generation="8"', 'b.dropped="2"',
  ]) {
    h.dom.window.__battleTestEval(`{
      const original = records;
      const a = JSON.parse(JSON.stringify(original[0]));
      const b = JSON.parse(JSON.stringify(original[1]));
      ${mutation}; records=[a,b]; playing=true; renderArena(a,50000,b);
      records=original;
    }`);
    assert.equal(h.dom.window.__fighterCalls.at(-1).x,0,mutation);
    h.dom.window.__paintCalls.length=0;
    h.dom.window.__battleTestEval(`{
      const original=records;
      const a=JSON.parse(JSON.stringify(original[0]));
      const b=JSON.parse(JSON.stringify(original[1]));
      ${mutation}; records=[a,b]; renderArena(b); records=original;
    }`);
    assert.equal(h.dom.window.__paintCalls.some(call=>call.a['data-cue']==='observed-trail'),false,mutation);
    assert.equal(h.dom.window.__paintCalls.some(call=>call.a['data-cue']==='inferred-damage-spark'),false,mutation);
  }
});

test('procedural combat cues use known telemetry and remain explicitly illustrative',async t=>{
  const h=await setup(false,{...summary,duration_us:200000},choreographyRows());t.after(()=>h.dom.window.close());
  await openFixture(h);
  const cues=name=>h.dom.window.__paintCalls.filter(call=>call.a['data-cue']===name);
  assert.ok(cues('inferred-shield').length);
  assert.match(cues('shield-health').at(-1).a.d,/h 22$/);
  h.dom.window.__paintCalls.length=0;
  h.dom.window.__battleTestEval('renderSample(records[1]);');
  assert.ok(cues('observed-trail').length);
  assert.equal(cues('inferred-damage-spark').length,8);
  assert.ok(cues('inferred-knockback').length);
  assert.ok(cues('inferred-attack-activity').length);
  assert.ok(h.dom.window.__paintCalls.some(call=>/Illustrative replay.*not confirmed hits/.test(call.text)));
  const effects=h.$('show-effects'), trails=h.$('show-trails');
  assert.ok(effects);assert.ok(trails);
  const raw=h.$('raw').textContent;
  h.dom.window.__paintCalls.length=0;
  effects.checked=false;effects.dispatchEvent(new h.dom.window.Event('change'));
  assert.equal(cues('inferred-damage-spark').length,0);
  assert.equal(cues('inferred-knockback').length,0);
  assert.ok(cues('observed-trail').length);
  h.dom.window.__paintCalls.length=0;
  trails.checked=false;trails.dispatchEvent(new h.dom.window.Event('change'));
  assert.equal(cues('observed-trail').length,0);
  assert.ok(h.dom.window.__fighterCalls.length);
  assert.equal(h.$('raw').textContent,raw);
  effects.checked=true;trails.checked=true;
  h.dom.window.__paintCalls.length=0;
  h.dom.window.__battleTestEval('renderArena(records[2], 150000);');
  assert.equal(cues('inferred-damage-spark').length,8);
  h.dom.window.__paintCalls.length=0;
  h.dom.window.__battleTestEval('renderArena(records[1], records[1].time_us + 180000);');
  assert.equal(cues('inferred-damage-spark').length,0);
  h.dom.window.__paintCalls.length=0;h.dom.window.__fighterCalls.length=0;
  h.dom.window.__battleTestEval(`{
    const row=JSON.parse(JSON.stringify(records[0]));
    Object.assign(row.fighters[0],{x:null,y:null,damage:null,vx:null,vy:null,frame:null,shield:[null,null],facing:null});
    renderSample(row);
  }`);
  assert.equal(h.dom.window.__fighterCalls.length,0);
  assert.equal(h.dom.window.__paintCalls.some(call=>call.a['data-cue']),false);
  assert.match(h.$('fighters').textContent,/Position X, Y: —/);
  assert.doesNotMatch(h.$('arena').innerHTML,/NaN|Infinity/);
});

test("playhead and event filters use separate page requests", async t => {
  const h = await setup();
  t.after(() => h.dom.window.close());
  h.$("library").value = "abc";
  h.$("library").dispatchEvent(new h.dom.window.Event("change"));
  await h.flush();
  assert.ok(h.$('fighter-details').open && !h.$('native-reads').open);
  h.$('native-reads').open = true;
  h.$('native-reads').dispatchEvent(new h.dom.window.Event('toggle'));
  assert.match(h.$('queries').textContent, /No available queries recorded/);
  assert.ok(h.$("timeline").querySelector("#controller"));
  const filter = h.dom.window.document.querySelector('#timeline [data-value="damage"]');
  filter.click();
  await h.flush();
  assert.equal(filter.getAttribute("aria-pressed"), "true");
  assert.match(h.calls.at(-1).url, /event_type=damage&part=events/);
  h.$("next").click();
  await h.flush();
  assert.match(h.calls.at(-1).url, /part=records/);
  h.$("events-current").click();
  await h.flush();
  assert.match(h.calls.at(-1).url, /event_index=1/);
});


test('archive sorts by match time, filters by fighter and device, and displays quality', async t => {
  const h = await setup(false, {...summary, version:8, quality:{incomplete_fighter_states:"12"}});
  t.after(() => h.dom.window.close());
  const original = h.dom.window.fetch;
  const name = "battle_2026-12-16_09-00-10_UTC_match-12_stage-2_1m20s_ended.bin";
  const logs = [
    {id:"def",saved_at:1234,bytes:4096,fighters:["Mario"],sources:[{name:"old.bin",target:"switch1"}]},
    {id:"abc",saved_at:1,bytes:512,fighters:["Kirby","Yoshi"],sources:[{name,target:"switch2"}]},
  ];
  h.dom.window.fetch = async (url, opts) => url === "/api/battle/library"
    ? {ok:true,json:async () => ({logs})} : original(url, opts);
  h.$("refresh").click(); await h.flush();
  assert.equal(h.$("library").options[1].value, "abc");
  h.$("archive-sort").value = "size"; h.$("archive-sort").onchange();
  assert.equal(h.$("library").options[1].value, "def");
  h.$("archive-search").value = "kirby stage 2"; h.$("archive-search").oninput();
  assert.equal(h.$("library").options.length, 2);
  h.$("archive-source").value = "switch1"; h.$("archive-source").onchange();
  assert.equal(h.$("library").options.length, 1);
  h.$("archive-source").value = "switch2"; h.$("archive-source").onchange();
  h.$("library").value = "abc"; h.$("library").onchange(); await h.flush();
  assert.match(h.$("archive-detail").textContent, /Switch 2/);
  assert.match(h.$("summary").textContent, /incomplete fighter states: 12/);
  h.$("export-raw").click(); await h.flush();
  assert.ok(h.downloads.includes(name.replace(".bin","-abc.bin")));
  h.$("summary").querySelector("details button").click();
  assert.ok(h.downloads.includes(name.replace(".bin","-abc.bin.quality.txt")));
});

test('local import accepts one self-contained recording and rejects sidecars', async t => {
  const h = await setup(true); t.after(() => h.dom.window.close());
  let files = [{name:"game.bin.quality.txt",size:8},{name:"game.bin",size:256,slice(){return this;}}];
  Object.defineProperty(h.$("import"),"files",{get:() => files});
  h.dom.window.FileReader = class {readAsDataURL(){this.result="data:;base64,AAAA";this.onload();}};
  h.$("import").onchange(); await h.flush();
  assert.match(h.$("status").textContent,/embedded/);
  files = [files[1]];
  h.$("import").onchange(); await h.flush(); await h.flush();
  const call = h.calls.find(c => c.url === "/api/battle");
  assert.equal(JSON.parse(call.options.body).report, undefined);
});

test('JSON export spans multiple pages and refuses incomplete results', async t => {
  const h = await setup(false, {...summary, count:251, event_count:101});
  t.after(() => h.dom.window.close());
  h.$("library").value = "abc";
  h.$("library").onchange(); await h.flush();
  let truncate = false;
  h.dom.window.fetch = async url => {
    const q = new URL(url, h.dom.window.location).searchParams;
    const events = q.get("part") === "events";
    const start = Number(q.get(events ? "event_start" : "start"));
    const length = start ? (truncate ? 0 : 1) : (events ? 100 : 250);
    return {ok:true,json:async () => ({[q.get("part")]:Array.from({length},(_,i)=>({index:start+i}))})};
  };
  h.$("export-json").click(); await h.flush(); await h.flush();
  const blob = h.downloads.find(item => item instanceof h.dom.window.Blob);
  const text = await new Promise(resolve => {
    const reader = new h.dom.window.FileReader();
    reader.onload = () => resolve(reader.result);
    reader.readAsText(blob);
  });
  const result = JSON.parse(text);
  assert.equal(result.records[250].index, 250);
  assert.equal(result.events[100].index, 100);
  const before = h.downloads.length;
  truncate = true;
  h.$("export-json").click(); await h.flush(); await h.flush();
  assert.equal(h.downloads.length, before);
  assert.match(h.$("status").textContent,/Incomplete records/);
});

test('live TCP paints latest state, disables stepping and stops on source changes',async t=>{
  const h=await setup();t.after(()=>h.dom.window.close());
  const original=h.dom.window.fetch, requests=[];
  h.dom.window.fetch=async(url,options)=>{
    if(url!=='/api/battle/telemetry')return original(url,options);
    const request=JSON.parse(options.body);requests.push(request);
    assert.equal(options.headers['X-Workbench-Token'],'test-token');
    return {ok:true,json:async()=>request.operation==='connect'?{token:'live'}:
      {status:'Live',session:'19',frames:3,generation:'7',sequence:'4',elapsed_us:500000,dropped:'2',native_failures:'1',row:rows[2],end_generation:'7',winner:4}};
  };
  h.$('tcp-host').value='192.168.1.10';h.$('tcp-connect').click();await h.flush();
  assert.deepEqual(requests[0],{operation:'connect',host:'192.168.1.10'});
  assert.match(h.$('summary').textContent,/Sequence 4.*Lifetime drops 2/);
  assert.match(h.$('match-result').textContent,/0-based.*2/);
  h.$('raw-format').click();
  assert.equal(JSON.parse(h.$('raw').textContent).fighters[0].damage,20);
  assert.ok(h.$('previous').disabled && h.$('play').disabled && h.$('export-json').disabled);
  h.$('library').value='abc';h.$('library').onchange();await h.flush();
  assert.ok(requests.some(r=>r.operation==='disconnect' && r.token==='live'));
  assert.equal(h.$('play').disabled,false);
});

test('offline KBTM playback seeks and advances by session time without enabling TCP',async t=>{
  const h=await setup(true);t.after(()=>h.dom.window.close());
  assert.ok(h.$('tcp-connect').disabled);
  Object.defineProperty(h.$('tcp-file'),'files',{value:[{size:100,name:'test.kbtm',slice(){return this;}}]});
  h.dom.window.FileReader=class {readAsDataURL(){this.result='data:application/octet-stream;base64,AAAA';this.onload();}};
  const requests=[];
  h.dom.window.fetch=async(url,options)=>{
    const request=JSON.parse(options.body);requests.push(request);
    const index=request.index??Math.min(2,Math.floor((request.time_us||0)/250000));
    return {ok:true,json:async()=>({session:'19',token:'replay',frames:3,generation:'7',row:rows[index],duration_us:500000,
      elapsed_us:rows[index].time_us,next_us:rows[index+1]?.time_us})};
  };
  h.$('tcp-file').onchange();await h.flush();
  assert.equal(requests[0].operation,'archive');assert.ok(h.$('tcp-connect').disabled);
  h.$('play').click();h.tick();await h.flush();
  assert.match(h.$('sample-stats').textContent,/Sample: 2\/3/);
  h.$('last').click();await h.flush();
  assert.match(h.$('sample-stats').textContent,/Sample: 3\/3/);
  assert.equal(requests.at(-1).index,2);
  h.$('tcp-stop').click();await h.flush();assert.equal(h.$('raw').textContent,'No sample');
});

test('Game Logger replays a scene-only timeline and clears fighter observations',async t=>{
  const h=await setup(true);t.after(()=>h.dom.window.close());
  Object.defineProperty(h.$('tcp-file'),'files',{value:[{size:1,name:'scene.kbtm',slice(){return this;}}]});
  h.dom.window.FileReader=class {readAsDataURL(){this.result='data:;base64,AA==';this.onload();}};
  h.dom.window.fetch=async(url,options)=>{
    const {operation,index=0}=JSON.parse(options.body);
    return {ok:true,json:async()=>operation==='events'?{event_start:0,event_total:2,events:[
      {index:0,time_us:0,text:'Scene: Idle'},{index:1,time_us:500000,text:'Kirby Assist overlay: Style'},
    ]}:{session:'19',token:'scene',frames:0,index,samples:2,row:null,duration_us:500000,
      elapsed_us:index*500000,scene:{phase:'Idle (nonbattle)',buttons:0x80000000},
      menu:index?{visible:true,page:'Style',fighter_kind:6}:null}};
  };
  h.$('tcp-file').onchange();await h.flush();
  assert.match(h.$('fighters').textContent,/No fighters observed/);
  assert.match(h.$('controller').textContent,/0x80000000/);
  assert.match(h.$('scene-status').textContent, /Idle \(nonbattle\)/);
  assert.ok(h.draws.some(d=>d.method==='fillText' && d.args[0]==='INTERMISSION'));
  assert.equal(h.$('play').disabled,false);
  h.$('events').querySelectorAll('button')[1].click();await h.flush();
  assert.match(h.$('scene-status').textContent,/Kirby Assist overlay: visible · Style/);
  assert.match(h.$('sample-stats').textContent,/Sample: 2\/2/);
});

test('Game Logger finalizes the recording in Downloads without a second browser copy',async t=>{
  const h=await setup();t.after(()=>h.dom.window.close());
  const requests=[];
  h.dom.window.fetch=async(url,options)=>{
    const request=JSON.parse(options.body);requests.push(request);
    assert.equal(options.headers['X-Workbench-Token'],'test-token');
    return {ok:true,json:async()=>({token:'stream',status:'Live',session:'19',frames:0,samples:1,
      scene:{phase:'Idle (nonbattle)'},elapsed_us:1,recording:request.operation==='poll',
      filename:'test.kbtm'}),blob:async()=>new h.dom.window.Blob(['KBTM'])};
  };
  h.$('tcp-connect').click();await h.flush();
  assert.match(h.$('record-status').textContent,/Recording/);
  h.$('tcp-stop').click(); await h.flush();
  assert.deepEqual(requests.filter(r=>r.operation!=='poll').slice(1).map(r=>[r.operation,r.token]),
    [['disconnect','stream']]);
  assert.match(h.$('record-status').textContent,/Saved .*Downloads\/test\.kbtm/);
  assert.equal(h.$('record-download'),null);
  assert.deepEqual(h.downloads,[]);
});


test('KBTM follow catches up when a seek crosses pages during an event request', async t => {
  const h = await setup(true); t.after(() => h.dom.window.close());
  const w = h.dom.window;
  const starts = [];
  w.fetch = async (_, options) => {
    const {start} = JSON.parse(options.body);
    starts.push(start);
    return {ok:true, json:async () => ({event_start:start, event_total:51,
      events:[{index:start, time_us:start * 1000, text:`Sample ${start}`}]})};
  };
  await w.__battleTestEval('tcp={live:false}; selected=0; events(0,true).then(()=>{}); selected=50');
  await h.flush();
  assert.deepEqual(starts, [0,50]);
  assert.match(h.$('events').textContent, /Sample 50/);
});

test('KBTM windows animate motion, retain trails and pause on native samples',async t=>{
  const h=await setup(true);t.after(()=>h.dom.window.close());
  const samples=choreographyRows().map((row,index)=>({session:'19',generation:'7',frames:3,samples:3,index,
    is_frame:true,row:{...row,global_counter:index},elapsed_us:row.time_us,duration_us:200000,next_us:index<2?(index+1)*100000:null}));
  const w=h.dom.window;
  w.fixture={...samples[0],neighbors:samples.slice(1)};
  w.__battleTestEval('tcp={live:false}; eventLoading=true; showTCP(window.fixture); $("play").click(); tick(playOrigin+50)');
  assert.equal(w.__fighterCalls.at(-1).x,10);
  w.__battleTestEval('tick(playOrigin+150)');
  assert.equal(w.__fighterCalls.at(-1).x,30);
  assert.ok(w.__paintCalls.some(call=>call.a['data-cue']==='observed-trail'));
  h.$('play').click();
  assert.equal(w.__fighterCalls.at(-1).x,20);
  assert.match(h.$('fighters').textContent,/Motion frame: 0.00/);
  assert.match(h.$('clock').textContent,/Interval 100.00 ms/);
  assert.match(h.$('sample-stats').textContent,/Update gaps: 0/);
  h.$('raw-format').click();
  assert.equal(JSON.parse(h.$('raw').textContent).fighters[0].x,20);
  await h.flush();
});

test('spectator view skips hidden inspector work and restores the current sample', async t => {
  const h = await setup(false, summary, choreographyRows()); t.after(()=>h.dom.window.close());
  await openFixture(h);
  const w = h.dom.window;
  h.$('spectator-view').click();
  const first = h.$('raw').textContent;
  w.__battleTestEval('renderSample(records[1])');
  assert.equal(h.$('raw').textContent, first);
  assert.equal(w.__fighterCalls.at(-1).x,20);
  h.$('spectator-view').click();
  assert.match(h.$('raw').textContent, /damage: 10/);
  assert.match(h.$('players').textContent,/10.0%.*Damage/);
});

test('live burst keeps a continuous clock but cuts directly to results and mapped inputs', async t => {
  const h = await setup(); t.after(()=>h.dom.window.close());
  const w = h.dom.window;
  let now = 0;
  w.performance.now = () => now;
  const samples = Array.from({length:10}, (_,index)=>({row:{fighters:[],update:String(index+1)},
    generation:'7',index,is_frame:true,elapsed_us:index*16667}));
  w.batch = samples.slice(0,5);
  w.__battleTestEval('tcp={live:true}; bufferLive({recent:window.batch})');
  now = 32;
  const before = w.__battleTestEval('liveTime(performance.now())');
  w.batch = samples.slice(5);
  w.__battleTestEval('bufferLive({recent:window.batch})');
  assert.equal(w.__battleTestEval('liveTime(performance.now())'),before);
  assert.equal(w.__battleTestEval('liveTime(500)'),samples.at(-1).elapsed_us);
  w.batch = [{index:10,elapsed_us:180000,is_frame:false,scene:{phase:'Results',buttons:0x20120},winner:5,end_generation:'7'}];
  w.__battleTestEval('bufferLive({recent:window.batch}); renderArena(records.at(-1))');
  assert.equal(w.__battleTestEval('liveTime(performance.now())'),180000);
  const text = h.draws.filter(d=>d.method==='fillText').map(d=>d.args[0]);
  assert.ok(text.some(s=>s.includes('TOP ENTRY  0 + 2')));
  assert.ok(text.some(s=>s.includes('A L R3')));
});

test('KBTM preloads only new samples and discards obsolete responses after seeking', async t => {
  const h = await setup(true); t.after(()=>h.dom.window.close());
  const w=h.dom.window;
  const samples = choreographyRows().map((row,index)=>({index,row,elapsed_us:row.time_us,next_us:row.time_us+100000}));
  w.first = samples[0];
  w.fetch = async () => ({ok:true,json:async()=>({...samples[1],neighbors:[samples[0]]})});
  await w.__battleTestEval('tcp={live:false,window:[window.first]}; records=tcp.window.map(telemetryRow); preloadReplay(tcp)');
  assert.equal(w.__battleTestEval('records.map(s=>s.index).join()'),'0,1');
  w.fetch = async () => ({ok:true,json:async()=>samples[2]});
  await w.__battleTestEval('const pending=preloadReplay(tcp); seekGeneration++; pending');
  assert.equal(w.__battleTestEval('records.length'),2);
});

test('live animation keeps inspector on the rendered sample without extrapolating',async t=>{
  const h=await setup();t.after(()=>h.dom.window.close());
  const w=h.dom.window;
  const recent=choreographyRows().map((row,index)=>({row,index,is_frame:true,generation:'7',elapsed_us:index*20000}));
  w.fixture={session:'19',generation:'7',frames:3,samples:3,elapsed_us:40000,status:'Live',recent};
  w.__battleTestEval('tcp={live:true}; showTCP(window.fixture); tick(tcp.origin+10)');
  assert.equal(w.__fighterCalls.at(-1).x,10);
  h.$('raw-format').click();
  assert.equal(JSON.parse(h.$('raw').textContent).fighters[0].x,0);
  assert.match(h.$('players').textContent, /0\.0%.*Guard/);
  assert.ok(h.$('time-scale').hidden);
  assert.equal(h.$('players').querySelector('.thumb'), null);
  w.__battleTestEval('tick(tcp.origin+500)');
  assert.match(h.$('players').textContent, /20\.0%.*Guard/);
  assert.equal(JSON.parse(h.$('raw').textContent).fighters[0].x,40);
  assert.equal(w.__fighterCalls.at(-1).x,40);
  assert.ok(h.$('next').disabled && h.$('last').disabled);
  await h.flush();
});

test('live scene follows the visible sample and distinguishes preview gaps from capture drops', async t => {
  const h = await setup(); t.after(() => h.dom.window.close());
  const w = h.dom.window;
  const recent = choreographyRows().map((row, index) => ({row, index, is_frame:true,
    generation:'7', elapsed_us:index * 20000, menu:{visible:true, page:['Style','TCP','Buttons'][index]}}));
  w.fixture = {session:'19', generation:'7', frames:3, samples:3, status:'Live', recent, menu:recent[2].menu};
  w.__battleTestEval('tcp={live:true}; showTCP(window.fixture)');
  assert.match(h.$('scene-status').textContent, /visible · Style/);
  w.__battleTestEval('tick(tcp.origin + 100)');
  assert.match(h.$('scene-status').textContent, /visible · Buttons/);
  w.fixture = {...w.fixture, samples:9, frames:9, recent:[{...recent[2],index:8,elapsed_us:160000}]};
  w.__battleTestEval('showTCP(window.fixture)');
  assert.match(h.$('status').textContent, /Preview missed 5 samples/);
  w.fixture = {...w.fixture, status:'Closed', recent:[]};
  w.__battleTestEval('showTCP(window.fixture)');
  assert.match(h.$('view-title').textContent, /Closed/);
  assert.ok(h.$('play').disabled);
  await h.flush();
});

test('frozen fields identify their sample and filters reset on source change', async t => {
  const h = await setup(); t.after(() => h.dom.window.close());
  await openFixture(h);
  h.$('raw-search').value = 'damage';
  h.$('hold-raw').click();
  h.$('next').click(); await h.flush();
  assert.match(h.$('field-state').textContent, /Frozen · sample 1.*Filtered/);
  h.$('library').value = ''; h.$('library').onchange(); await h.flush();
  assert.equal(h.$('raw-search').value, '');
  assert.equal(h.$('field-state').textContent, '');
});

test('reported overlay pages, unknowns and hiding replace the previous canvas state',async t=>{
  const h=await setup();t.after(()=>h.dom.window.close());
  const w=h.dom.window;
  for(const page of ['Ledge','Buttons','Assists','Fighter','Style','TCP','Diagnostics',null]) {
    w.menuFixture={visible:true,page,fighter_kind:0};
    h.draws.length=0;
    w.__battleTestEval('renderArena({noFrame:true,scene:{phase:"Results"},menu:window.menuFixture})');
    assert.ok(h.draws.some(d=>d.method==='fillText' && d.args[0]==='Kirby Assist overlay · '+(page??'unknown page')));
  }
  h.draws.length=0;
  w.__battleTestEval('renderArena({noFrame:true,menu:{visible:false,page:"Style"}})');
  assert.ok(!h.draws.some(d=>d.method==='fillText' && d.args[0].includes('Kirby Assist overlay')));
  assert.ok(!h.draws.some(d=>d.method==='fillText' && d.args[0].includes('Style')));
});
