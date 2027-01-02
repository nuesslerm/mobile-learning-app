const liveClock = new Intl.DateTimeFormat('en-GB', {
  timeZone: 'Europe/Berlin', day:'numeric', month:'short', hour:'2-digit', minute:'2-digit', second:'2-digit',
});

function liveTime(row) {
  return Date.parse(row.at) - (row.elapsed || 0);
}

function liveSource(row) {
  if(row.repair || row.level>0)return 'Reader';
  const mode = { hybrid:'Hybrid', ax:'AX', image:'Image', text:'Text' }[row.input];
  return mode ? mode + (row.followUp ? ' · Follow-up' : ' · Initial') : 'Reader';
}

function liveRole(row) {
  if(row.repair)return 'Repair answer';
  if(row.role==='solution' && row.level>0)return 'Alternative '+row.level;
  return {route:'Route follow-up',solution:'Generate answer',alternative:'Alternative'}[row.role] || 'Model call';
}

function liveFailure(row) {
  if(row.outcome==='running' || row.outcome==='finished') return '';
  const reasons = {
    line_limit:'The executor rejected the request because it exceeded the 1 MiB stdin line limit.',
    input_rejected:'The executor could not write the request to Claude Code.',
    rate_limit:'Claude reported a rate limit.', usage_limit:'Claude reported a usage limit.',
    auth:'Claude authentication failed.', too_large:'The provider rejected the input size.',
    pipe_closed:'The connection to the CLI closed.', signal:'The CLI was terminated by a signal.',
    timeout:'The CLI did not respond in time.', reader_closed:'Reader stopped receiving the stream.',
    interactive:'The CLI requested interactive input.', process_ended:'The Claude Code process exited early.',
    stream_ended:'Claude stopped streaming before completion.', executor:'The executor reported a failure.',
    disconnect:'The provider disconnected.', connection:'The connection failed.',
    overloaded:'The provider reported overload.', invalid_request:'The provider rejected the request.',
    rate_limited:'The provider rate-limited this request.', access_denied:'The provider rejected access.',
    cancelled:'The call was cancelled.', provider_unavailable:'The provider was unavailable.',
    request_rejected:'The provider rejected the request.',
  };
  const end = row.outcome==='deadline' ? 'RCA stopped generation at the deadline.' :
    reasons[row.failure] || reasons[row.outcome] || 'The exact cause was not recorded.';
  const phase = row.first!=null ? 'First text arrived at '+fmt(row.first)+'.' :
    row.providerStarted || row.activity!=null ? 'The provider started but returned no text.' :
    'No provider start or model text was recorded.';
  if(row.failure==='line_limit' && row.bytes>1048576)
    return end+' '+row.bytes.toLocaleString('en-US')+' bytes sent, '+(row.bytes-1048576).toLocaleString('en-US')+' over the limit. No model output.';
  const duration=row.start==null?'': ' Call duration '+fmt(row.elapsed-row.start)+'.';
  return end+' '+phase+duration;
}

function liveStatus(row) {
  if (row.outcome === 'running') {
    if (Date.now() - Date.parse(row.at) > 60000) return ['No recent update','bad'];
    if (row.first == null) return [row.providerStarted?'Waiting for text':'Starting model',''];
    const section = Object.keys(row.sections).find(key=>row.sections[key].end == null);
    return [section ? 'Streaming ' + section.toLowerCase() : 'Streaming','good'];
  }
  if(row.outcome==='cancelled')return ['Stopped',''];
  if(row.outcome==='finished')return [row.elapsed>30000?'Finished · over target':'Finished','good'];
  return [(row.outcome==='deadline'?'Deadline':'Failed')+' · '+liveProblem(row),'bad'];
}

function liveElapsed(row) {
  const age = Date.now() - Date.parse(row.at);
  if(row.outcome !== 'running' || age > 60000) return row.elapsed;
  return (row.elapsed || 0) + Math.max(0,age);
}

function liveOffset(at,row,end) {
  return at?Math.min(end,Math.max(row.start,Date.parse(at)-liveTime(row))):null;
}

function liveTimings(row,end,lane) {
  const failed=liveProblem(row);
  const done=row.outcome!=='running';
  const offset=at=>liveOffset(at,row,end);
  const sent=offset(row.sentAt);
  const provider=offset(row.providerAt);
  if(row.start>0) lane('Before dispatch',0,row.start,'live-wait');
  if(failed==='Executor input') {
    lane('Dispatch',row.start,sent,'live-wait');
    lane('Executor input',sent??row.start,end,'live-model');
  } else {
    if(sent!=null || failed==='Dispatch')lane('Dispatch',row.start,sent,'live-wait');
    if(sent!=null && (provider!=null || !row.providerStarted))lane('Executor input',sent,provider,'live-wait');
    if(failed!=='Dispatch' && (row.providerStarted || row.first!=null || row.activity!=null || done)){
      const start=provider??row.start;
      lane('Generation',start,end,'live-model');
      lane('First text',start,row.first,'live-wait');
    }
    for(const [name,section] of Object.entries(row.sections).sort((a,b)=>a[1].start-b[1].start)) {
      lane(name,section.start,section.end,'live-section');
    }
  }
}

function liveWaterfall(parent, row) {
  const end = liveElapsed(row);
  const title = el('div',parent,null,'live-title');
  el('h2',title,'Latency waterfall');
  const [label,style] = liveStatus(row);
  const actions=el('div',title,null,'live-title');
  if(row.role!=='route' && row.outcome==='finished')
    go(actions,'View answer ↓','latest',{capture:row.id,focus:'answer',span:null,detail:null},'live-jump');
  el('strong',actions,label,style);
  el('p',parent,[liveClock.format(liveTime(row)),liveRole(row),liveSource(row),row.model,row.effort,row.id.slice(0,8)].filter(Boolean).join('  /  '));
  const failure=row.outcome==='cancelled'?'':liveFailure(row);
  if(failure) el('div',parent,failure,'live-failure');
  const stats = el('div',parent,null,'live-stats');
  for(const [name,value] of [['First model text',row.first],['Answer text',row.sections.Answer?.first],['Code text',row.sections.Code?.first],[row.outcome==='running'?'Elapsed':'End',end]]) {
    const stat=el('div',stats);
    el('span',stat,name);
    el('strong',stat,fmt(value));
  }
  const scale = Math.max(1000,Math.ceil(end/1000)*1000);
  const axis = el('div',parent,null,'live-axis');
  for(let i=0;i<=4;i++) el('span',axis,+(scale*i/4000).toFixed(2)+'s');
  const failed=liveProblem(row);
  const done=row.outcome!=='running';
  let selectedSpan;
  function lane(name,start,finish,kind) {
    if(start==null) return;
    const stop=Math.max(start,finish??end);
    const bad=failed===name;
    const selected=params.get('span')===name;
    const classes='live-lane'+(bad?' live-error':'');
    const line=done?go(parent,'','latest',{capture:row.id,span:name,detail:null},classes):el('div',parent,null,classes);
    if(selected && done) {
      selectedSpan={name,start,end:stop};
      line.setAttribute('aria-current','true');
    }
    el('span',line,(bad?'× ':'')+name);
    el('span',line,fmt(stop-start));
    const track=el('div',line,null,'live-track');
    const bar=el('div',track,null,kind);
    bar.style.left='min(calc(100% - 3px), '+(100*start/scale)+'%)';
    bar.style.width=(100*(stop-start)/scale)+'%';
    line.title=name+' · '+fmt(start)+' – '+fmt(stop)+(bad?' · Failed':'');
  }
  if(row.start==null)el('p',parent,'Waiting for the first timing report…');
  else liveTimings(row,end,lane);
  el('p',parent,(done?'Select a span to inspect the call. ':'')+'Time from RCA start · 30 s target · excludes phone rendering.');
  if(selectedSpan)void liveInspector(parent,row,selectedSpan);
  const codeEnd=row.sections.Code?.end;
  if(codeEnd!=null && row.outcome==='finished')
    el('p',parent,'Code finished at '+fmt(codeEnd)+' · '+fmt(end-codeEnd)+' to finish the remaining sections.');
  const details=el('div',parent,null,'live-trace');
  const facts=[
    ['Request ID',row.id],
    ['Executor input',row.bytes ? row.bytes.toLocaleString('en-US')+' bytes · '+plural(row.images,'image') : 'Size unavailable'],
    ['Provider start',row.providerStarted?'Received':'No event'],
    ['First activity',fmt(row.activity)],
    ['Output tokens',row.outputTokens??'—'],
  ];
  for (const [label,value] of facts) {
    const field=el('div',details);
    el('span',field,label);
    el('code',field,value);
  }
}

export async function latestView() {
  shell('Reader benchmarks');
  const host=main;
  host.classList.add('live-reader');
  const pinned=params.get('capture');
  const actions=heading('Latest','Reader model calls  /  Berlin time  /  Excluded from benchmark scores');
  const state=el('span',actions,'Connecting…');
  state.setAttribute('role','status');
  if(pinned) go(actions,'Follow newest','latest',{capture:null,span:null,detail:null},'primary');
  const panel=el('section',host,null,'panel live-chart');
  const chart=el('div',panel);
  const updateAnswer=liveAnswer(panel);
  const sheet=el('section',host,null,'panel sheet');
  const table=el('table',el('div',sheet,null,'overflow'));
  const header=el('tr',el('thead',table));
  for (const label of ['Started','Input','Task','Model / effort','Status','First text','Elapsed']) el('th',header,label);
  const body=el('tbody',table);
  let rows=[];
  let last='';
  let displayed;
  function related(row,entries) {
    if(!row?.answer || row.role==='route')return [];
    return entries.filter(r=>r!==row && r.role!=='route' && r.answer===row.answer && r.generation===row.generation);
  }
  function render(entries) {
    const current=pinned?entries.find(row=>row.id===pinned):entries[0];
    const siblings=related(current,entries);
    const key=JSON.stringify([current,siblings.map(r=>[r.id,r.outcome])]);
    if(key!==displayed || current?.outcome==='running') {
      chart.replaceChildren();
      displayed=key;
      if(current) {
        liveWaterfall(chart,current);
        for(const other of siblings) {
          const [label,style]=liveStatus(other);
          const text=liveRole(other)+' · '+other.id.slice(0,8)+' · '+label+' →';
          go(chart,text,'latest',{capture:other.id,span:null,detail:null},'live-related '+style);
        }

      } else el('p',chart,pinned?'This call is outside the latest 100.':'Waiting for the first Reader capture.');
    }
    updateAnswer(current);
    const focused=body.contains(document.activeElement)?document.activeElement?.href:null;
    body.replaceChildren();
    for(const row of entries) {
      const tr=el('tr',body,null,row===current?'live-selected':'');
      const cell=el('td',tr);
      const link=go(cell,liveClock.format(liveTime(row)),'latest',{capture:row.id,span:null,detail:null});
      if(row===current) link.setAttribute('aria-current','true');
      if(focused===link.href) link.focus({preventScroll:true});
      tr.onclick=e=>{if(!e.target.closest('a') && !getSelection()?.toString())link.click()};
      el('td',tr,liveSource(row));
      const task=el('td',tr,liveRole(row));
      el('small',task,row.id.slice(0,8));
      el('td',tr,[row.model,row.effort].filter(Boolean).join(' · '));
      const [label,style]=liveStatus(row);
      const status=el('td',tr,label,style);
      const repair=related(row,entries).find(r=>r.repair && liveProblem(r));
      if(repair && row.outcome==='finished')el('small',status,'Repair failed · '+repair.id.slice(0,8),'bad');
      if(style==='bad' && liveFailure(row))el('small',status,liveFailure(row).split('. ')[0]);
      el('td',tr,fmt(row.first));
      el('td',tr,fmt(liveElapsed(row)));
    }
  }
  async function refresh() {
    if(!host.isConnected)return;
    try {
      const response=await fetch('latest.json',{cache:'no-store',signal:AbortSignal.timeout(5000)});
      if(!response.ok)throw Error('Feed unavailable');
      const data=await response.json();
      if(!host.isConnected)return;
      const key=JSON.stringify(data.entries);
      rows=data.entries;
      if(key!==last || rows.some(r=>r.outcome==='running'))render(rows);
      last=key;
      const live=data.following && Math.abs(Date.now()-data.updated)<15000;
      state.textContent=live?'● Live':data.following?'Updates paused':'Snapshot';
      state.className=live?'good':'';
    } catch {
      state.textContent='Feed offline · retrying';
      state.className='bad';
      if(!last && !displayed)chart.textContent='No live timing feed is available on this host.';
    }
    if(host.isConnected)setTimeout(()=>void refresh(),document.hidden?4000:750);
  }
  await refresh();
}

export function localRuns(table) {
  const tr=table.tBodies[0].insertRow(0);
  tr.className='local-runs clickable';
  const name=tr.insertCell();
  name.colSpan=3;
  const link=go(name,'Local Runs','latest',{capture:null,detail:null,span:null});
  const info=el('small',name,'Reader activity · excluded from benchmark scores');
  const status=tr.insertCell();
  status.colSpan=4;
  go(tr.insertCell(),'View runs ›','latest',{capture:null,detail:null,span:null});
  tr.onclick=e=>{if(!e.target.closest('a') && !getSelection()?.toString())link.click()};
  async function checkFeed(){
    if(!tr.isConnected)return;
    try {
      const feed=await fetch('latest.json',{cache:'no-store',signal:AbortSignal.timeout(5000)});
      if(feed.status===404){tr.remove();return}
      if(!feed.ok)throw Error('Feed unavailable');
      const data=await feed.json();
      const last=data.entries[0];
      const active=data.entries.filter(row=>row.outcome==='running').length;
      const live=data.following && Math.abs(Date.now()-data.updated)<15000;
      info.textContent=last?'Latest · '+liveClock.format(liveTime(last))+' Berlin · Unscored':'No local activity yet';
      status.textContent=[live?'● Live':'Snapshot',plural(data.entries.length,'call'),active?active+' running':''].filter(Boolean).join(' · ');
      status.className=live?'good':'';
    } catch {
      status.textContent='Feed offline';
    }
    if(tr.isConnected)setTimeout(()=>void checkFeed(),document.hidden?15000:3000);
  }
  void checkFeed();
}
