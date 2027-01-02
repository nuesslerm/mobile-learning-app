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
  const fences=value.match(/^(?:\x60{3}|~~~)/gm);
  if(fences?.length%2)value+='\n'+fences.at(-1);
  const pattern=/^(?:\x60{3}|~~~)([\w+-]*)[^\n]*\n([\s\S]*?)^(?:\x60{3}|~~~)\s*$/gm;
  const blocks=Array.from(value.matchAll(pattern));
  if(!blocks.length) el('pre',host,value.trimEnd());
  for(const [,lang,code] of blocks) {
    const target=lang==='pseudocode'?el('details',host):host;
    if(lang) el(target===host?'h4':'summary',target,cap(lang));
    el('pre',target,code.trimEnd());
  }
}

function liveResult(host) {
  const title=el('div',host);
  const question=el('div',host);
  const grid=el('div',host,null,'live-columns');
  const code=el('div',grid);
  const explanation=el('div',grid);
  let previous={};
  return sections=>{
    const streaming=sections.status==='streaming';
    const changed=keys=>keys.some(key=>sections[key]!==previous[key]);
    if(changed(['status','missing'])) {
      title.replaceChildren();
      if(streaming)el('h2',title,'Streaming Reader answer');
      else if(sections.status==='failed'){
        el('h2',title,'Incomplete Reader answer');
        el('div',title,sections.missing?.length?'Reader validation failed · '+sections.missing.join(', '):'The model returned text but Reader could not finalize this answer.','live-failure');
      }else el('h2',title,'Final Reader answer');
    }
    if(changed(['Code','status'])) {
      const open=code.querySelector('details')?.open;
      code.replaceChildren();
      el('h3',code,'Code');
      if(sections.Code)liveCode(code,sections.Code);
      else el('p',code,streaming?'Waiting for code…':'No code section in this answer.');
      if(open && code.querySelector('details'))code.querySelector('details').open=true;
    }
    const lesson=changed(['Answer','Example','Takeaway','Walkthrough','Cost','status']);
    if(lesson || changed(['Question'])) {
      const preview=window.readerPreview?.(sections);
      if(changed(['Question']) || !previous.Answer)liveQuestion(question,sections,preview);
      if(lesson)liveExplanation(explanation,sections,preview);
    }
    previous=sections;
  };
}

function liveQuestion(host,sections,preview) {
  const open=host.querySelector('details')?.open;
  host.replaceChildren();
  if(preview?.bullets.length){
    el('p',host,preview.bullets.join(' · '),'live-copy');
    if(preview.full){
      const full=el('details',host);
      full.open=!!open;
      el('summary',full,'Full problem');
      el('div',full,preview.full,'live-copy');
    }
  } else if(sections.Question && !/^[-*#\s]+$/.test(sections.Question))el('p',host,preview?.full || sections.Question.trim(),'live-copy');
}

function liveExplanation(host,sections,preview) {
  host.replaceChildren();
  el('h3',host,'Explanation');
  if(preview){host.append(preview.panel);return}
  for(const key of ['Answer','Example','Takeaway','Walkthrough','Cost']) {
    if(!sections[key])continue;
    if(key!=='Answer')el('h4',host,key);
    el('div',host,sections[key].trim(),'live-copy');
  }
  if(!host.querySelector('.live-copy'))el('p',host,sections.status==='streaming'?'Waiting for explanation…':'No explanation section in this answer.');
}

export function liveAnswer(parent) {
  let active;
  return row=>{
    if(active && active.id!==row?.id) {
      active.host.remove();
      active=null;
    }
    if(!row || row.role==='route' || !liveUuid.test(row.id))return;
    if(!active) {
      const host=el('section',parent,null,'live-output');
      active={id:row.id,host,row};
      void followAnswer(active);
    }
    active.row=row;
  };
}

async function followAnswer(state) {
  const {host,id}=state;
  let focused=false;
  const status=el('p',host,'Waiting for Reader text…');
  const content=el('div',host);
  const render=liveResult(content);
  const started=Date.now();
  while(host.isConnected) {
    const {row}=state;
    const running=row.outcome==='running';
    const finished=row.outcome==='finished';
    try {
      let final=null;
      if(finished && liveUuid.test(row.answer) && Number.isSafeInteger(row.generation))
        final=await livePrivate('answer-'+row.answer.toLowerCase()+'-'+row.generation);
      const sections=final || (running && row.first==null ? null : await livePrivate('draft-'+id));
      if(!host.isConnected)return;
      if(sections) {
        render(sections);
        if(!focused && params.get('focus')==='answer' && !params.has('y'))
          requestAnimationFrame(()=>host.scrollIntoView({block:'start'}));
        focused=true;
      }
      if(final){status.remove();return}
      if(!running && !finished){
        if(!sections)host.remove();
        else {
          status.remove();
          content.querySelector('h2').textContent='Partial Reader answer · '+liveStatus(row)[0];
        }
        return;
      }
      if(finished && Date.now()-Date.parse(row.at)>60000) {
        status.hidden=false;
        status.textContent='No final Reader answer was saved. Select a span to inspect model output.';
        if(sections)content.querySelector('h2').textContent='Last draft';
        return;
      }
      status.hidden=running && !!sections;
      status.textContent=running?'Waiting for Reader text…':'Waiting for the saved Reader answer…';
    } catch {
      status.hidden=false;
      status.textContent='Could not load the private Reader answer. Retrying…';
    }
    if(Date.now()-started>90000){status.hidden=false;status.textContent='Live answer updates paused. Reload to reconnect.';return}
    await new Promise(resolve=>setTimeout(resolve,document.hidden?4000:running?350:750));
  }
}

export function livePrompt(text) {
  const boundary=text.search(/^(?:Evidence: |Accessibility text \(|Prior solution:|Previously selected answer:|Earlier extraction \(|Selected task:|NEW material:|Draft:|The previous turns above are context\.)/m);
  return boundary<0 ? {request:text,context:''} : {request:text.slice(0,boundary).trimEnd(),context:text.slice(boundary)};
}

function liveContent(host,record,tab) {
  const blocks=record.wire?.message?.content;
  const content=Array.isArray(blocks)?blocks:record.parts||[];
  if(tab==='Response') {
    el('pre',host,record.response || 'No model text was returned.');
    if(record.exchanges?.length)el('pre',host,JSON.stringify(record.exchanges,null,2));
    return;
  }
  const texts=content.filter(block=>block.type==='text').map(block=>livePrompt(block.text));
  if(tab==='Request') {
    el('h4',host,[record.provider,record.model,record.effort].filter(Boolean).join(' · '));
    const images=content.filter(block=>block.type==='image').length;
    const context=texts.some(part=>part.context);
    if(images || context) {
      const label=[context?'Source text':'',images?plural(images,'image'):''].filter(Boolean).join(' and ');
      go(host,label+' → Context','latest',{capture:record.invocation,span:params.get('span'),detail:'Context'});
    }
    for(const text of texts)if(text.request)el('pre',host,text.request);
    return;
  }
  if(tab==='Context') {
    el('h4',host,'Screenshots and source data');

    for(const block of content) {
      const src=block.source;
      if(block.type!=='image' || !/^image\/(png|jpeg|webp)$/.test(src?.media_type))continue;
      const image=el('img',host);
      image.alt='Screenshot sent to the model';
      image.src='data:'+src.media_type+';base64,'+src.data;
    }
    for(const text of texts)if(text.context)el('pre',host,text.context);
    if(record.context) {
      el('h4',host,'Session');
      el('pre',host,JSON.stringify(record.context,null,2));
    }
  }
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
