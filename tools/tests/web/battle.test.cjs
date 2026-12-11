const {test} = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const {JSDOM} = require('../../workbench_ui/node_modules/jsdom');
const root = path.resolve(__dirname,'../../workbench_ui');
const summary = {duration_us:500000,count:3,finish:'Ended',event_count:1,gaps:'0',omitted_callbacks:'0',warnings:[],input_recorded:false};
const rows = Array.from({length:3},(_,index)=>({index,update:String(index+1),time_us:index*250000,stage:null,fighters:[{slot:0,id:42,name:'<unsafe>',status_name:'Wait',status:0,damage:index*10,x:index*5,y:0,vx:0,vy:0,facing:1,frame:0,motion:'0x123'}]}));
async function setup(offline=false, logSummary=summary, logRows=rows) {
  const dom = new JSDOM(fs.readFileSync(path.join(root,'battle.html'),'utf8').replace('__TOKEN__','"test-token"').replace('__OFFLINE__',String(offline)),{runScripts:'outside-only',url:'http://127.0.0.1:9000/battle/'});
  dom.window.BATTLE_TOKEN='test-token';dom.window.BATTLE_OFFLINE=offline;
  const calls=[],downloads=[]; let frame;
  dom.window.URL.createObjectURL=blob=>{downloads.push(blob);return 'blob:test';};dom.window.URL.revokeObjectURL=()=>{};
  dom.window.HTMLAnchorElement.prototype.click=function(){downloads.push(this.download);};
  dom.window.requestAnimationFrame = callback => {frame=callback;}; dom.window.setInterval=()=>0;
  dom.window.fetch=async (url,options)=>{
    calls.push({url,options});let result;
    if(url==='/ui/smash-ultimate-assets/catalog.json')result={fighters:[{kind:6,path:'portraits/full/kirby.png'}],stages:[{name:'Battlefield',path:'stages/BattlefieldIconSSBU.png'}]};
    else if(url==='/api/battle/library')result={logs:[{id:'abc',bytes:1000}]};
    else if(url==='/api/battle')result=JSON.parse(options.body).operation==='list'?{files:['match_1.bin'],directory:'/battle_logs'}:{id:'abc'};
    else {const query=new URL(url,dom.window.location).searchParams;const start=query.has('time_us')?Math.min(2,Math.floor(Number(query.get('time_us'))/250000)):Number(query.get('start')||0);result={summary:logSummary,start,records:logRows.slice(start),event_start:0,event_total:1,events:[{index:1,time_us:250000,type:'damage',text:'Observed damage increase'}]};}
    return {ok:true,json:async()=>result,blob:async()=>new dom.window.Blob(['raw binary'])};
  };
  dom.window.eval(fs.readFileSync(path.join(root,'battle.js'),'utf8'));
  const flush=()=>new Promise(resolve=>setImmediate(resolve)); await flush();
  return {dom,calls,downloads,flush,tick:()=>frame(dom.window.performance.now()+300),$:id=>dom.window.document.getElementById(id)};
}

test('library selection decodes safely, seeks events, steps and plays',async t=>{
  const h=await setup();t.after(()=>h.dom.window.close());
  h.$('library').value='abc';h.$('library').dispatchEvent(new h.dom.window.Event('change'));await h.flush();
  assert.match(h.$('summary').textContent,/Samples: 3/);assert.match(h.$('fighters').textContent,/<unsafe>/);
  assert.equal(h.$('fighters').querySelector('unsafe'),null);assert.match(h.$('warnings').textContent,/inputs were not recorded/);
  h.$('events').querySelector('button').click();await h.flush();assert.match(h.$('clock').textContent,/Sample 2\/3/);
  h.$('previous').click();await h.flush();assert.match(h.$('clock').textContent,/Sample 1\/3/);
  h.$('next').click();await h.flush();assert.match(h.$('clock').textContent,/Sample 2\/3/);
  h.$('play').click();h.tick();assert.match(h.$('clock').textContent,/Sample 3\/3/);assert.equal(h.$('play').textContent,'Play');
  h.$('export-raw').click();await h.flush();assert.ok(h.downloads.includes('battle-abc.bin'));
  h.$('export-json').click();await h.flush();assert.ok(h.downloads.includes('battle-abc.json'));
  assert.ok(h.calls.every(call=>call.options.headers['X-Workbench-Token']==='test-token'));
});

test('FTP grouped flow is explicit and invalidates files when target changes',async t=>{
  const h=await setup();t.after(()=>h.dom.window.close());
  assert.equal(h.calls.some(call=>call.url==='/api/battle'),false);
  h.$('remote-list').click();await h.flush();assert.equal(h.$('remote-file').options.length,2);
  h.$('remote-file').value='match_1.bin';h.$('download').click();await h.flush();await h.flush();
  assert.match(h.$('summary').textContent,/Samples: 3/);
  h.$('target').value='switch2';h.$('target').dispatchEvent(new h.dom.window.Event('change'));
  h.$('download').click();await h.flush();assert.match(h.$('status').textContent,/List and choose/);
  assert.equal(h.calls.filter(call=>call.url==='/api/battle').length,2);
});

test('offline mode disables FTP without disabling local library',async t=>{
  const h=await setup(true);t.after(()=>h.dom.window.close());
  assert.equal(h.$('remote-list').disabled,true);assert.equal(h.$('download').disabled,true);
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
  assert.match(h.$('fighters').textContent,/Attack-observed object/);
  assert.match(h.$('fighters').textContent,/Surface down/);
  assert.match(h.$('fighters').textContent,/Lifecycle packet/);
  assert.equal(h.$('arena').querySelectorAll('rect').length,1);
  assert.equal(h.$('arena').querySelectorAll('circle').length,1);
  assert.match(h.$('clock').textContent,/Interval 16.67 ms/);
});

test('playback jumps, keyboard navigation and visibility preserve recorded data',async t=>{
  const h=await setup();t.after(()=>h.dom.window.close());
  h.$('library').value='abc';h.$('library').dispatchEvent(new h.dom.window.Event('change'));await h.flush();
  assert.equal(h.$('previous').disabled,true);
  h.dom.window.document.body.dispatchEvent(new h.dom.window.KeyboardEvent('keydown',{key:'End',bubbles:true}));await h.flush();
  assert.match(h.$('clock').textContent,/Sample 3\/3/);assert.equal(h.$('next').disabled,true);
  h.$('jump-time').value='0.25';h.$('jump').click();await h.flush();
  assert.match(h.$('clock').textContent,/Sample 2\/3/);
  h.$('jump-time').dispatchEvent(new h.dom.window.KeyboardEvent('keydown',{key:'Home',bubbles:true}));await h.flush();
  assert.match(h.$('clock').textContent,/Sample 2\/3/);
  h.$('jump-time').value='1';h.$('jump').click();assert.match(h.$('status').textContent,/within the recording/);
  const raw=h.$('raw').textContent;
  h.$('show-fighters').checked=false;h.$('show-fighters').dispatchEvent(new h.dom.window.Event('change'));
  assert.equal(h.$('arena').querySelectorAll('circle').length,0);assert.equal(h.$('raw').textContent,raw);
  h.$('show-fighters').checked=true;h.$('show-fighters').dispatchEvent(new h.dom.window.Event('change'));
  const fighter=h.$('fighter-filters').querySelector('input');fighter.checked=false;fighter.dispatchEvent(new h.dom.window.Event('change'));
  assert.equal(h.$('arena').querySelectorAll('circle').length,0);
  h.$('first').click();await h.flush();assert.match(h.$('clock').textContent,/Sample 1\/3/);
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

test('local fighter portraits and selected stage backdrops render with fallback',async t=>{
  const visualRows=rows.map(row=>({...row,fighters:row.fighters.map(f=>({...f,kind:6,situation:0}))}));
  const h=await setup(false,summary,visualRows);t.after(()=>h.dom.window.close());
  h.$('library').value='abc';h.$('library').dispatchEvent(new h.dom.window.Event('change'));await h.flush();
  assert.match(h.$('asset-status').textContent,/1 fighter portraits/);
  let portrait=h.$('arena').querySelector('image');
  assert.match(portrait.getAttribute('href'),/portraits\/full\/kirby.png$/);
  h.$('stage-art').selectedIndex=1;h.$('stage-art').dispatchEvent(new h.dom.window.Event('change'));
  assert.equal(h.$('arena').querySelectorAll('image').length,2);
  assert.match(h.$('arena').querySelector('image').getAttribute('href'),/BattlefieldIconSSBU.png$/);
  portrait=[...h.$('arena').querySelectorAll('image')].find(image=>image.getAttribute('href').includes('portraits'));
  portrait.dispatchEvent(new h.dom.window.Event('error'));
  assert.equal(h.$('arena').querySelectorAll('image').length,1);
  assert.equal(h.$('arena').querySelector('circle').getAttribute('r'),'12');
  h.$('show-fighters').checked=false;h.$('show-fighters').dispatchEvent(new h.dom.window.Event('change'));
  assert.equal(h.$('arena').querySelectorAll('circle').length,0);
});
