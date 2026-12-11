const {test} = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const {JSDOM} = require('../../workbench_ui/node_modules/jsdom');
const root = path.resolve(__dirname,'../../workbench_ui');
const summary = {duration_us:500000,count:3,finish:'Ended',event_count:1,gaps:'0',omitted_callbacks:'0',warnings:[],input_recorded:false};
const rows = Array.from({length:3},(_,index)=>({index,update:String(index+1),time_us:index*250000,stage:null,fighters:[{slot:0,id:42,name:'<unsafe>',status_name:'Wait',status:0,damage:index*10,x:index*5,y:0,vx:0,vy:0,facing:1,frame:0,motion:'0x123'}]}));
async function setup(offline=false) {
  const dom = new JSDOM(fs.readFileSync(path.join(root,'battle.html'),'utf8').replace('__TOKEN__','"test-token"').replace('__OFFLINE__',String(offline)),{runScripts:'outside-only',url:'http://127.0.0.1:9000/battle/'});
  dom.window.BATTLE_TOKEN='test-token';dom.window.BATTLE_OFFLINE=offline;
  const calls=[],downloads=[]; let frame;
  dom.window.URL.createObjectURL=blob=>{downloads.push(blob);return 'blob:test';};dom.window.URL.revokeObjectURL=()=>{};
  dom.window.HTMLAnchorElement.prototype.click=function(){downloads.push(this.download);};
  dom.window.requestAnimationFrame = callback => {frame=callback;}; dom.window.setInterval=()=>0;
  dom.window.fetch=async (url,options)=>{
    calls.push({url,options});let result;
    if(url==='/api/battle/library')result={logs:[{id:'abc',bytes:1000}]};
    else if(url==='/api/battle')result=JSON.parse(options.body).operation==='list'?{files:['match_1.bin'],directory:'/battle_logs'}:{id:'abc'};
    else {const query=new URL(url,dom.window.location).searchParams;const start=query.has('time_us')?Math.min(2,Math.floor(Number(query.get('time_us'))/250000)):Number(query.get('start')||0);result={summary,start,records:rows.slice(start),event_start:0,event_total:1,events:[{index:1,time_us:250000,type:'damage',text:'Observed damage increase'}]};}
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
