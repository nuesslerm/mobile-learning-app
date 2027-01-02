const liveUuid = /^[\da-f]{8}-(?:[\da-f]{4}-){3}[\da-f]{12}$/i;

async function livePrivate(file) {
  const request = await fetch('live-private/'+file+'.json',{cache:'no-store',signal:AbortSignal.timeout(8000)});
  if(request.status===404) return null;
  if(!request.ok) throw Error('Private record unavailable');
  return request.json();
}

function liveProblem(row) {
  if(['finished','running','cancelled'].includes(row.outcome)) return '';
  if(['line_limit','input_rejected'].includes(row.failure)) return 'Executor input';
  if(row.first==null) return row.providerStarted || row.activity!=null ? 'First text' : 'Dispatch';
  const open=Object.keys(row.sections).find(key=>row.sections[key].end==null);
  return open || 'Generation';
}

function liveCode(host,value) {
  const pattern=/^(?:\x60{3}|~~~)([\w+-]*)[^\n]*\n([\s\S]*?)^(?:\x60{3}|~~~)\s*$/gm;
  const blocks=Array.from(value.matchAll(pattern));
  if(!blocks.length) el('pre',host,value.trimEnd());
  for(const [,lang,code] of blocks) {
    const target=lang==='pseudocode'?el('details',host):host;
    if(lang) el(target===host?'h4':'summary',target,cap(lang));
    el('pre',target,code.trimEnd());
  }
}

function liveResult(host,sections) {
    if(sections.status==='failed'){
      el('h2',host,'Incomplete Reader answer');
      el('div',host,sections.missing?.length?'Reader validation failed · '+sections.missing.join(', '):'The model returned text but Reader could not finalize this answer.','live-failure');
    }else el('h2',host,'Final Reader answer');
    const preview=window.readerPreview?.(sections);
    if(preview?.bullets.length){
      el('p',host,preview.bullets.join(' · '),'live-copy');
      if(preview.full){
        const full=el('details',host);
        el('summary',full,'Full problem');
        el('div',full,preview.full,'live-copy');
      }
    } else if(sections.Question)el('p',host,preview?.full || sections.Question.trim(),'live-copy');
    const grid=el('div',host,null,'live-columns');
    const code=el('div',grid);
    el('h3',code,'Code');
    if(sections.Code)liveCode(code,sections.Code);
    else el('p',code,'No code section in this answer.');
    const explanation=el('div',grid);
    el('h3',explanation,'Explanation');
    if(preview){explanation.append(preview.panel);return}
    for(const key of ['Answer','Example','Takeaway','Walkthrough','Cost']) {
      if(!sections[key])continue;
      if(key!=='Answer')el('h4',explanation,key);
      el('div',explanation,sections[key].trim(),'live-copy');
    }
    if(!explanation.querySelector('.live-copy'))el('p',explanation,'No explanation section in this answer.');
}

export async function liveAnswer(parent,row) {
  if(row.role==='route' || row.outcome!=='finished') return;
  const host=el('section',parent,null,'live-output');
  const status=el('p',host,'Loading final Reader answer…');
  try {
    let sections=null;
    if(liveUuid.test(row.answer) && Number.isSafeInteger(row.generation)) {
      const file='answer-'+row.answer.toLowerCase()+'-'+row.generation;
      sections=await livePrivate(file);
      if(!sections && Date.now()-Date.parse(row.at)<60000 && host.isConnected) {
        status.textContent='Model finished · waiting for the saved Reader answer';
        setTimeout(()=>{if(host.isConnected){host.remove();void liveAnswer(parent,row)}},1500);
        return;
      }
    }
    if(!host.isConnected)return;
    if(!sections) {
      status.textContent='No final Reader answer was saved for this call. Select a span to inspect available model output.';
      return;
    }
    liveResult(host,sections);
    status.remove();
    if(params.get('focus')==='answer' && !params.has('y'))
      requestAnimationFrame(()=>host.scrollIntoView({block:'start'}));
  } catch {
    status.textContent='Could not load the private Reader answer. Reload to try again.';
  }
}

function liveContent(host,record,tab) {
  const blocks=record.wire?.message?.content;
  const content=Array.isArray(blocks)?blocks:record.parts||[];
  if(tab==='Response') {
    el('pre',host,record.response || 'No model text was returned.');
    if(record.exchanges?.length)el('pre',host,JSON.stringify(record.exchanges,null,2));
    return;
  }
  if(tab==='Context') {
    el('pre',host,JSON.stringify(record.context,null,2));
    for(const block of content) {
      const src=block.source;
      if(block.type!=='image' || !/^image\/(png|jpeg|webp)$/.test(src?.media_type))continue;
      const image=el('img',host);
      image.alt='Screenshot sent to the model';
      image.src='data:'+src.media_type+';base64,'+src.data;
    }
    el('h4',host,'Text context in the prompt');
  } else {
    el('h4',host,[record.provider,record.model,record.effort].filter(Boolean).join(' · '));
  }
  for(const block of content) if(block.type==='text')el('pre',host,block.text);
  const raw=el('details',host);
  el('summary',raw,'Request JSON including image data');
  raw.ontoggle=()=>{
    if(raw.open && !raw.querySelector('pre'))el('pre',raw,JSON.stringify(record.wire??record.parts,null,2));
  };
}

export async function liveInspector(parent,row,span) {
  const panel=el('section',parent,null,'live-inspector');
  const title=el('div',panel,null,'live-title');
  el('h3',title,span.name+' · '+fmt(span.start)+' – '+fmt(span.end));
  const failed=liveProblem(row);
  if(failed===span.name)el('strong',title,'Failed','bad');
  const tabs=el('nav',panel);
  const names=failed?['Failure','Request','Context','Response']:['Request','Context','Response'];
  const tab=names.includes(params.get('detail'))?params.get('detail'):failed===span.name?'Failure':span.name==='Code'||span.name==='Answer'?'Response':'Request';
  for(const name of names) {
    const link=go(tabs,name,'latest',{capture:row.id,span:span.name,detail:name});
    if(tab===name)link.setAttribute('aria-current','page');
  }
  if(!params.has('y'))requestAnimationFrame(()=>panel.scrollIntoView({block:'start'}));
  if(tab==='Failure') {
    el('div',panel,failed+' · '+liveFailure(row),'live-failure');
    return;
  }
  el('p',panel,'Model call '+row.id+' · '+(row.failure==='line_limit'?'Rejected before delivery':'Shared by all spans in this call'));
  const note=el('p',panel,'Loading…');
  try {
    const record=liveUuid.test(row.id)?await livePrivate(row.id):null;
    if(!panel.isConnected)return;
    if(!record || record.invocation!==row.id) {
      note.textContent='Private request and response data are unavailable for this call.';
      return;
    }
    note.remove();
    liveContent(panel,record,tab);
  } catch {
    note.textContent='Could not load this private record. Reload to try again.';
  }
}
