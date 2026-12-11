'use strict';
const $ = id => document.getElementById(id);
const colors = ['#88bfff','#ff9ab6','#9be0b2','#ffd18a','#c6a5ff','#7ad9da'];
let identity = '', summary = null, records = [], pageStart = 0, selected = 0, eventStart = 0, eventTotal = 0;
let playing = false, playOrigin = 0, playTime = 0, loading = false, generation = 0, busy = false, eventGeneration = 0, seekGeneration = 0;
const seconds = value => (value / 1e6).toFixed(3) + 's';
function status(text, error = false) { $('status').textContent = text; $('status').classList.toggle('error', error); }
async function api(path, data) {
  const response = await fetch(path, {headers: {'X-Workbench-Token': BATTLE_TOKEN, ...(data ? {'Content-Type':'application/json'} : {})}, ...(data ? {method:'POST',body:JSON.stringify(data)} : {})});
  const result = await response.json();
  if (!response.ok) throw new Error(result.error || 'Request failed');
  return result;
}
function pause() { playing = false; $('play').textContent = 'Play'; }
function node(tag, text, parent) { const element = document.createElement(tag); element.textContent = text; if (parent) parent.append(element); return element; }
function query(start = 0, time = null) {
  const params = new URLSearchParams({id:identity,start:String(start),event_start:String(eventStart),event_type:$('event-type').value});
  if (time !== null) params.set('time_us', String(Math.round(time)));
  return '/api/battle/log?' + params;
}
function overview() {
  $('summary').replaceChildren(); const metrics = node('div','',$('summary')); metrics.className = 'metrics';
  for (const [name,value] of [['Duration',seconds(summary.duration_us)],['Samples',summary.count],['Finish',summary.finish],['Events',summary.event_count],['Gaps',summary.gaps],['Omitted callbacks',summary.omitted_callbacks]]) {
    const metric = node('div',name + ': ' + value,metrics); metric.className = 'metric';
  }
  $('warnings').replaceChildren(); summary.warnings.forEach(text => node('li',text,$('warnings')));
  if (!summary.input_recorded) node('li','Controller inputs were not recorded; button presses cannot be reconstructed.',$('warnings'));
  $('seek').max = summary.duration_us;
  for (const id of ['next','previous','seek']) $(id).disabled = !summary.count;
  $('play').disabled = summary.count < 2;
  $('export-raw').disabled = $('export-json').disabled = false;
}
function renderEvents(result) {
  eventTotal = result.event_total; eventStart = result.event_start; $('events').replaceChildren();
  for (const event of result.events) {
    const button = node('button',seconds(event.time_us) + ' · ' + event.text,$('events'));
    button.onclick = () => { pause(); seek(event.time_us); };
  }
  if (!result.events.length) node('p','No matching observed events.',$('events'));
  $('events-back').disabled = eventStart === 0; $('events-next').disabled = eventStart + result.events.length >= eventTotal;
  $('event-page').textContent = eventTotal ? `${eventStart + 1}–${eventStart + result.events.length} of ${eventTotal}` : '0 events';
}
function svg(tag, attributes, text) { const element = document.createElementNS('http://www.w3.org/2000/svg',tag); for (const [key,value] of Object.entries(attributes)) element.setAttribute(key,String(value)); if (text) element.textContent = text; $('arena').append(element); }
function renderSample(row) {
  if (!row) { $('arena').replaceChildren(); $('fighters').replaceChildren(); $('raw').textContent = 'No observations in this recording'; $('clock').textContent = '0.000s'; return; }
  selected = row.index; $('seek').value = row.time_us;
  $('clock').textContent = `${seconds(row.time_us)} · Sample ${row.index + 1}/${summary.count} · Update ${row.update} · Stage ${row.stage ?? 'not recorded'}`;
  $('raw').textContent = JSON.stringify(row,null,2); $('fighters').replaceChildren(); $('arena').replaceChildren();
  const xs = row.fighters.map(f => f.x), ys = row.fighters.map(f => f.y);
  const left = Math.min(-120,...xs) - 20, right = Math.max(120,...xs) + 20, bottom = Math.min(-60,...ys) - 20, top = Math.max(120,...ys) + 20;
  const x = value => 30 + (value-left)/(right-left)*740, y = value => 330 - (value-bottom)/(top-bottom)*300;
  svg('line',{x1:30,y1:y(0),x2:770,y2:y(0),stroke:'#465064','stroke-dasharray':'5 5'});
  svg('text',{x:36,y:24,fill:'#aeb8c8','font-size':13},'Position map · auto-fit axes · dashed line is y=0, not a platform');
  row.fighters.forEach(f => {
    const color = colors[f.slot % colors.length]; svg('circle',{cx:x(f.x),cy:y(f.y),r:12,fill:color});
    svg('text',{x:x(f.x)+16,y:y(f.y)-12,fill:color,'font-size':13},`${f.name} · ${f.damage.toFixed(1)}%`);
    svg('line',{x1:x(f.x),y1:y(f.y),x2:x(f.x)+Math.sign(f.facing)*20,y2:y(f.y),stroke:color,'stroke-width':3});
    const card = node('div','',$('fighters')); card.className = 'fighter'; card.style.borderColor = color;
    node('strong',`${f.name} · slot ${f.slot} · ID ${f.id}`,card);
    node('p',`${f.status_name} (${f.status}) · ${f.damage.toFixed(1)}% · stocks ${f.stocks ?? 'unknown'}`,card);
    node('p',`Position ${f.x.toFixed(2)}, ${f.y.toFixed(2)} · velocity ${f.vx.toFixed(2)}, ${f.vy.toFixed(2)} · motion ${f.motion} · animation frame ${f.frame.toFixed(2)}`,card);
    node('p',`Shield ${f.shield ? f.shield.map(v=>v.toFixed(1)).join('/') : 'unknown'} · jumps ${f.jumps ? f.jumps.join('/') + ' used/max' : 'unknown'} · ${f.damage_stop ? 'Damage stop' : f.stopped ? 'Stopped' : 'Not stopped'}`,card);
  });
  if (!row.fighters.length) node('p','No fighters observed in this sample.',$('fighters'));
}
async function seek(time = null, start = 0, resume = false) {
  if (!identity) return;
  loading = true; const request = ++seekGeneration; const current = generation; const eventsCurrent = eventGeneration;
  try {
    const result = await api(query(start,time)); if (current !== generation || request !== seekGeneration) return;
    records = result.records; pageStart = result.start; summary = result.summary;
    if (eventsCurrent === eventGeneration) renderEvents(result);
    renderSample(records[0]);
    if (resume && playing) { playOrigin = performance.now(); playTime = records[0]?.time_us || 0; }
  } catch(error) { if (current === generation && request === seekGeneration) { pause(); status(error.message,true); } } finally { if (request === seekGeneration) loading = false; }
}
async function openLog(id) {
  pause(); generation++; eventGeneration++; seekGeneration++; loading = false; identity = id; eventStart = 0;
  records = []; summary = null;
  for (const control of ['play','next','previous','seek','export-raw','export-json']) $(control).disabled = true;
  $('summary').textContent = 'No recording loaded'; $('events').replaceChildren(); $('fighters').replaceChildren(); $('arena').replaceChildren(); $('warnings').replaceChildren(); $('raw').textContent = 'No sample'; $('clock').textContent = '0.000s';
  if (!id) { status('Choose a recording.'); return; }
  const current = generation;
  try {
    const result = await api(query()); if (current !== generation) return;
    summary = result.summary; records = result.records; pageStart = 0; overview(); renderEvents(result); renderSample(records[0]);
    status('Recording loaded. Analysis is local; playback uses recorded timestamps.');
  } catch(error) { identity = ''; status(error.message,true); }
}
async function library(chosen = identity) {
  const result = await api('/api/battle/library'); $('library').replaceChildren(new Option('Choose a recording',''));
  for (const log of result.logs) $('library').add(new Option(`${log.saved_at ? new Date(log.saved_at*1000).toLocaleString() + ' · ' : ''}${log.id.slice(0,12)} · ${(log.bytes/1024).toFixed(1)} KiB`,log.id));
  $('library').value = chosen;
  if (result.limited) status('Showing the 500 newest archived logs.');
}
async function action(callback) {
  if (busy) return; busy = true; pause();
  const controls = ['remote-list','download','import','refresh','library','target','export-raw','export-json']; controls.forEach(id => $(id).disabled = true);
  try { await callback(); } catch(error) { status(error.message,true); }
  finally { busy = false; controls.forEach(id => $(id).disabled = false); $('export-raw').disabled = $('export-json').disabled = !identity || !summary; if (BATTLE_OFFLINE) $('remote-list').disabled = $('download').disabled = true; }
}
$('remote-list').onclick = () => action(async () => {
  status('Listing saved game logs over FTP…'); const target = $('target').value;
  const result = await api('/api/battle',{operation:'list',target});
  $('remote-file').replaceChildren(new Option('Choose a game log',''));
  result.files.forEach(name => $('remote-file').add(new Option(name,name)));
  $('remote-file').dataset.target = target;
  status(`${result.files.length} logs in ${result.directory}. Choose one to download.`);
});
$('target').onchange = () => { $('remote-file').replaceChildren(new Option('List logs for this device','')); };
$('download').onclick = () => action(async () => {
  if (!$('remote-file').value || $('remote-file').dataset.target !== $('target').value) throw new Error('List and choose a log for the selected Switch first');
  status('Downloading and validating battle log…');
  const result = await api('/api/battle',{operation:'download',target:$('target').value,name:$('remote-file').value});
  await library(result.id); await openLog(result.id);
});
$('import').onchange = () => action(async () => {
  const file = $('import').files[0]; if (!file) return;
  if (file.size > 8*1024*1024 || file.size < 128) throw new Error('Choose a battle .bin between 128 bytes and 8 MiB');
  status('Importing and validating local battle log…');
  const content = await new Promise((resolve,reject) => { const reader = new FileReader(); reader.onerror = () => reject(new Error('Unable to read file')); reader.onload = () => resolve(String(reader.result).split(',')[1]); reader.readAsDataURL(file); });
  const result = await api('/api/battle',{operation:'import',content}); await library(result.id); await openLog(result.id); $('import').value = '';
});
$('refresh').onclick = () => action(() => library()); $('library').onchange = () => openLog($('library').value);
$('seek').onchange = () => { pause(); seek(Number($('seek').value)); };
$('previous').onclick = () => { pause(); seek(null,Math.max(0,selected-1)); };
$('next').onclick = () => { pause(); seek(null,Math.min(summary.count-1,selected+1)); };
$('play').onclick = () => {
  if (playing) { pause(); return; } if (!records.length) return;
  if (selected >= summary.count-1) { seek(null,0).then(() => $('play').click()); return; }
  playing = true; playOrigin = performance.now(); playTime = records[selected-pageStart]?.time_us || 0; $('play').textContent = 'Pause';
};
$('speed').onchange = pause;
function tick(now) {
  if (playing && !loading && records.length) {
    const time = Math.min(summary.duration_us,playTime + (now-playOrigin)*1000*Number($('speed').value));
    if (time > records[records.length-1].time_us && records[records.length-1].index < summary.count-1) seek(time,0,true);
    else {
      let low=0,high=records.length; while(low<high){const mid=(low+high)>>1;if(records[mid].time_us<=time)low=mid+1;else high=mid;}
      const row = records[Math.max(0,low-1)];
      if (row.index !== selected) renderSample(row);
      if (time >= summary.duration_us) pause();
    }
  }
  requestAnimationFrame(tick);
}
requestAnimationFrame(tick);
async function events(offset) {
  eventStart = offset; const current = ++eventGeneration; const log = identity;
  try { const result = await api(query(selected)); if (current === eventGeneration && log === identity) renderEvents(result); } catch(error) { status(error.message,true); }
}
$('event-type').onchange = () => { if(identity) events(0); };
$('events-back').onclick = () => events(Math.max(0,eventStart-100)); $('events-next').onclick = () => events(eventStart+100);
function save(blob,name) { const url=URL.createObjectURL(blob), link=document.createElement('a');link.href=url;link.download=name;link.click();setTimeout(()=>URL.revokeObjectURL(url),1000); }
$('export-raw').onclick = () => action(async () => {
  const response = await fetch('/api/battle/raw?id='+identity,{headers:{'X-Workbench-Token':BATTLE_TOKEN}});
  if (!response.ok) throw new Error('Original recording unavailable'); save(await response.blob(),'battle-'+identity.slice(0,12)+'.bin');
});
$('export-json').onclick = () => action(async () => {
  status('Exporting decoded observations…'); const all = [], log = identity;
  for (let start=0;start<summary.count;start+=250) { const result=await api('/api/battle/log?'+new URLSearchParams({id:log,start:String(start)}));all.push(...result.records); }
  save(new Blob([JSON.stringify({id:log,summary,records:all},null,2)],{type:'application/json'}),'battle-'+log.slice(0,12)+'.json');status('Decoded JSON exported.');
});
if (BATTLE_OFFLINE) { $('remote-list').disabled = $('download').disabled = true; status('Offline smoke: local imports and playback only; FTP disabled.'); }
library().catch(error => status(error.message,true));
setInterval(() => api('/api/battle/library').catch(() => {}),30000);
