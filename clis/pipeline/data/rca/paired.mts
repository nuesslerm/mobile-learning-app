export function sameSubmission(a, b) {
  return (
    !!a.task &&
    a.task === b.task &&
    !!a.variant &&
    a.variant === b.variant &&
    !!a.inputHash &&
    a.inputHash === b.inputHash &&
    a.card.step === b.card.step &&
    Number.isInteger(a.card.step) &&
    a.card.step > 0 &&
    Array.isArray(a.history) &&
    a.history.length >= a.card.step &&
    a.history.every((hash) => typeof hash === 'string' && hash.length > 0) &&
    JSON.stringify(a.history) === JSON.stringify(b.history)
  );
}

export function pairedSettings(row, layout) {
  return {
    Model: row.model,
    Reasoning: row.effort,
    Speed:
      row.fast === true ? 'Fast' : row.fast === false ? 'Standard' : 'Default',
    Pipeline: row.pipeline,
    Prompt: row.prompt,
    Layout: layout,
    Study: row.benchmark?.name || row.phase,
    Revision: row.revision,
    Repetition: row.rep,
    Device: row.device,
    Target: row.target,
    Observed: row.actual?.join(', '),
    'Prompt hash': row.promptHash,
  };
}

export function pairOptions(rows, pinned) {
  return rows
    .filter((r) => sameSubmission(pinned, r))
    .flatMap((row) =>
      [
        'original',
        ...(row.rerender ? ['updated'] : []),
        ...(row.preview ? ['preview'] : []),
      ].map((layout) => ({
        row,
        layout,
        settings: pairedSettings(row, layout),
      }))
    );
}

export const pairDifferences = (a, b) =>
  Object.keys(a.settings).filter((k) => a.settings[k] !== b.settings[k]);

export function nearestPair(options, previous, field, value) {
  const cost = (opt) =>
    pairDifferences(previous, opt).reduce(
      (sum, key) =>
        sum +
        ([
          'Model',
          'Reasoning',
          'Speed',
          'Pipeline',
          'Prompt',
          'Layout',
        ].includes(key)
          ? 10
          : 1),
      0
    );
  const candidates = options.filter(
    (opt) => !field || opt.settings[field] === value
  );
  return candidates.sort(
    (a, b) =>
      cost(a) - cost(b) ||
      Number(b.row.startedNs || 0) - Number(a.row.startedNs || 0) ||
      a.row.id.localeCompare(b.row.id)
  )[0];
}

function pairHref(opt) {
  const url = new URL('rca.html', location.href);
  url.searchParams.set('call', opt.row.id);
  url.searchParams.set('reader', opt.layout);
  if(query.has('return')) url.searchParams.set('return',query.get('return'));
  return url;
}

function pairChoice(opt) {
  const url = new URL(location.href);
  url.hash = '';
  for(const key of ['details','y','open','finding','event','t'])url.searchParams.delete(key);
  url.searchParams.set('beside', opt.row.id);
  url.searchParams.set('layout', opt.layout);
  url.searchParams.delete('clip');
  url.searchParams.delete('elapsed');
  return url;
}

function selectPair(root, a, b, options) {
  const form = el('div', root, null, 'pair-fields');
  for (const key of [
    'Model',
    'Reasoning',
    'Speed',
    'Pipeline',
    'Prompt',
    'Layout',
    'Study',
    'Repetition',
  ]) {
    const values = [...new Set(options.map((opt) => opt.settings[key]))];
    if (['Study', 'Repetition'].includes(key) && values.length === 1) continue;
    const label = el('label', form, 'B / ' + key);
    const select = el('select', label);
    select.id = 'pair-' + key.toLowerCase();
    for (const value of values) {
      const match = nearestPair(options, b, key, value);
      const option = new Option(
        pairLabel(key, value),
        match.row.id + '/' + match.layout,
        false,
        value === b.settings[key]
      );
      option.title = pairDifferences(a, match).join(' · ');
      select.add(option);
    }
    select.disabled = values.length === 1;
    select.onchange = () =>
      location.assign(
        pairChoice(nearestPair(options, b, key, values[select.selectedIndex]))
      );
  }
  const exact = options.filter((opt) => pairDifferences(opt, b).length === 0);
  if (exact.length > 1) {
    const select = el('select', el('label', form, 'B / Recording'));
    for (const opt of exact)
      select.add(
        new Option(opt.row.id.slice(0, 8), opt.row.id, false, opt === b)
      );
    select.onchange = () =>
      location.assign(pairChoice(exact[select.selectedIndex]));
  }
  const change = el('div', root, null, 'pair-diff');
  const keys = pairDifferences(a, b).filter(
    (key) =>
      !(
        key === 'Observed' &&
        [a, b].every((opt) => opt.settings.Observed === opt.settings.Model)
      )
  );
  el(
    'strong',
    change,
    'Changed from A · ' + (keys.join(' · ') || 'Same settings')
  );
  el('span', change, 'Closest recorded settings for this input');
  const more = el('details', root, null, 'pair-settings');
  el('summary', more, 'Compare all settings');
  const labels = el('div', more);
  for (const name of ['Setting', 'A · Pinned', 'B']) el('strong', labels, name);
  for (const key of Object.keys(a.settings)) {
    const row = el('div', more, null, keys.includes(key) ? 'different' : '');
    el('strong', row, key);
    for (const opt of [a, b]) el('span', row, opt.settings[key] ?? 'Unknown');
  }
}

function pairLabel(key, value) {
  if (key === 'Layout')
    return {
      preview: 'Unscored preview',
      updated: 'Revised layout',
      original: 'Original',
    }[value];
  if (key === 'Model') return reviewModel(value);
  return value ?? 'Unknown';
}

function pairHeading(root, a) {
  const head = el('header', root);
  const back = el('a', head, '← Replay');
  back.href = pairHref(a);
  el('a', head, 'Benchmark history', 'bench-home').href = 'trends.html#history';
  el(
    'h1',
    head,
    (a.row.task === 'workers' ? 'Shared workers' : a.row.task) +
      '   /   Side by side'
  );
  el(
    'span',
    head,
    [
      a.row.card.step === 1 ? 'Initial' : 'Follow-up',
      displayMode(a.row.variant),
      a.row.inputHash
        ? 'Input ' + a.row.inputHash.slice(0, 8)
        : 'Input unknown',
    ].join('   /   ')
  );
  document.title = a.row.task + ' · Side by side';
}

export function displayPair(rows, pin) {
  const root = el('main', document.body);
  root.id = 'pair';
  document.querySelector('main').hidden = true;
  const a = {
    row: rows.find((r) => r.id === pin.id),
    layout: pin.trial.version,
  };
  a.settings = pairedSettings(a.row, a.layout);
  pairHeading(root, a);
  const choices = pairOptions(rows, a.row).filter(
    (opt) => opt.row.id !== a.row.id || opt.layout !== a.layout
  );
  const other = choices.filter((opt) => opt.row.model !== a.row.model);
  const b =
    query.get('beside') === 'nearest'
      ? nearestPair(other.length ? other : choices, a)
      : choices.find(
          (opt) =>
            opt.row.id === query.get('beside') &&
            opt.layout === (query.get('layout') || 'original')
        );
  if (!b) {
    el(
      'p',
      root,
      !sameSubmission(a.row, a.row)
        ? 'Source history or input identity is missing. A safe comparison is unavailable.'
        : 'No matching recording for this problem, source history, input, step and layout.'
    );
    if (choices.length)
      el('a', root, 'Find a recorded match').href = pairChoice(
        nearestPair(choices, a)
      );
    el('a', root, 'Open pinned replay').href = pairHref(a);
    return;
  }
  history.replaceState(
    null,
    '',
    query.get('beside') === 'nearest' ? pairChoice(b) : location.href
  );
  selectPair(root, a, b, choices);
  const clockBar = el('section', root, null, 'pair-clock');
  const nav = el('nav', root, null, 'pair-nav');
  for (const [letter, opt] of [
    ['A', a],
    ['B', b],
  ]) {
    const link = el(
      'a',
      nav,
      letter + ' · ' + reviewModel(opt.row.model) + ' · ' + opt.row.effort
    );
    link.href = '#side-' + letter;
  }
  const grid = el('section', root, null, 'pair-grid');
  const sides = [pairCard(grid, a, 'A'), pairCard(grid, b, 'B')];
  pairedMedia(clockBar, sides.map((side) => side.video).filter(Boolean));
  pairedWaterfalls(root, sides);
  pairNavigation(root);
}

function pairCard(parent, opt, letter) {
  const block = el('section', parent, null, 'pair-side');
  block.id = 'side-' + letter;
  const head = el('div', block, null, 'pair-head');
  const title = el('div', head, null, 'change-top');
  el(
    'strong',
    title,
    [
      letter === 'A' ? 'A / Pinned' : 'B',
      ...['Model', 'Reasoning', 'Speed', 'Layout'].map((k) =>
        pairLabel(k, opt.settings[k])
      ),
    ].join(' · ')
  );
  el('a', title, 'Replay ↗').href = pairHref(opt);
  el(
    'small',
    head,
    [
      benchmarkChange(opt.row)?.name || opt.row.phase,
      opt.row.prompt,
      opt.row.id.slice(0, 8),
    ]
      .filter(Boolean)
      .join(' · ')
  );
  const evidence = trialRecording(opt.row, opt.layout);
  const row = evidence.trial.row;
  const media = el('div', block, null, 'pair-media');
  const video = pairVideo(media, row, opt.layout);
  const summary = el('div', block, null, 'pair-results');
  for (const [name, grade] of [
    ['Explanation', row.card.beginner],
    ['Code', row.card.correctness],
    ['Agreement', row.card.consistency],
  ]) {
    const line = el('div', summary, null, 'change-top');
    el('strong', line, name);
    el(
      'strong',
      line,
      studyVerdict(grade),
      grade === true ? 'good' : grade === false ? 'bad' : ''
    );
    if (name === 'Explanation')
      el(
        'p',
        summary,
        row.reviews?.[0]?.reason ||
          row.review ||
          'No visual assessment available.'
      );
    if (name === 'Code') {
      const prefix = row.checks?.length
        ? row.checks.filter(Boolean).length + '/' + row.checks.length + ' · '
        : '';
      el('p', summary, prefix + studyCodeReason(row));
    }
  }
  const trace = el('section', block, null, 'pair-trace');
  const answers = el('div', block, null, 'pair-answers');
  readerExplanation(answers, row);
  readerCode(answers, row, studyCodeReason(row));
  return { video, trace, row, spans: evidence.spans };
}

function pairVideo(parent, row, layout) {
  if (!row.clip || !validId.test(row.receipt)) {
    el('p', parent, 'No recording for this rendering.');
    return;
  }
  const clip = el('video', parent);
  clip.playsInline = true;
  clip.muted = true;
  clip.preload = 'auto';
  const base =
    'clips/' + row.receipt + (layout === 'original' ? '' : '-' + layout);
  if (row.frames) clip.poster = base + '-compact.png';
  clip.onerror = () =>
    clip.replaceWith(document.createTextNode('Recording unavailable.'));
  clip.src = base + '.mp4';
  return clip;
}

function pairSlider(parent, key, label) {
  const range = el('input', parent);
  range.setAttribute('aria-label', label);
  range.id = 'pair-' + key;
  range.type = 'range';
  range.step = '0.001';
  range.min = '0';
  range.value = '0';
  return range;
}
function pairTime(key, value) {
  const link = new URL(location.href);
  link.searchParams.set(key, value.toFixed(3));
  history.replaceState(null, '', link);
}
function pairedMedia(parent, clips) {
  if (!clips.length) {
    parent.hidden = true;
    return;
  }
  const play = el('button', parent, 'Play');
  const range = pairSlider(parent, 'clip', 'Rendering playback');
  const readout = el('output', parent);
  el(
    'small',
    parent,
    'Reader review clips · recorded after generation. Shorter clips hold their last frame.'
  );
  let at = Math.max(0, Number(query.get('clip')) || 0),
    request;
  function show(time) {
    at = Math.min(time, Number(range.max));
    range.value = String(at);
    readout.textContent =
      at.toFixed(2) + ' / ' + Number(range.max).toFixed(2) + ' s';
    for (const clip of clips) {
      if (!Number.isFinite(clip.duration)) continue;
      const t = Math.min(at, clip.duration);
      if (clip.paused || Math.abs(clip.currentTime - t) > 0.1)
        clip.currentTime = t;
    }
  }
  function stop() {
    cancelAnimationFrame(request);
    clips.forEach((c) => c.pause());
    play.textContent = 'Play';
    pairTime('clip', at);
  }
  function ready() {
    range.max = String(
      Math.max(
        0,
        ...clips.map((c) => (Number.isFinite(c.duration) ? c.duration : 0))
      )
    );
    play.disabled = range.disabled = Number(range.max) === 0;
    if (!range.disabled) show(Math.max(at, Number(query.get('clip')) || 0));
  }
  for (const c of clips) c.addEventListener('loadedmetadata', ready);
  ready();
  range.oninput = () => {
    show(Number(range.value));
    stop();
  };
  play.onclick = () => {
    if (play.textContent === 'Pause') {
      stop();
      return;
    }
    if (at >= Number(range.max)) show(0);
    const leader = clips
      .filter((c) => Number.isFinite(c.duration))
      .sort((a, b) => b.duration - a.duration)[0];
    play.textContent = 'Pause';
    for (const clip of clips) if (at < clip.duration) clip.play().catch(stop);
    function tick() {
      show(leader.currentTime);
      if (leader.ended) stop();
      else request = requestAnimationFrame(tick);
    }
    tick();
  };
}
function pairedWaterfalls(root, sides) {
  const max = Math.max(
    0,
    ...sides.flatMap((s) => s.spans.map((span) => span.endMs))
  );
  const controls = el('div', root, null, 'pair-axis');
  root.querySelector('.pair-nav').before(controls);
  el('span', controls, 'Generation · seconds from submission');
  const range = pairSlider(controls, 'elapsed', 'Generation elapsed time');
  range.max = String(max / 1000);
  range.disabled = !max;
  const readout = el('output', controls);
  const draw = () => {
    readout.textContent = Number(range.value).toFixed(2) + ' s';
    root.style.setProperty(
      '--at',
      (Number(range.value) * 100000) / (max || 1) + '%'
    );
  };
  range.value = String(Number(query.get('elapsed')) || 0);
  range.oninput = () => {
    draw();
    pairTime('elapsed', Number(range.value));
  };
  draw();
  for (const { trace, row, spans } of sides) {
    const fmt = (t) => (Number.isFinite(t) ? secondsLabel(t) : '—');
    el('h2', trace, 'Latency waterfall');
    el(
      'p',
      trace,
      'First text ' +
        fmt(row.first) +
        ' · Complete ' +
        fmt(row.card.completionMs) +
        ' · ' +
        (row.tokens ?? '—') +
        ' tokens'
    );
    const hint = el(
      'output',
      trace,
      'Select an event to align both timelines.'
    );
    if (!spans.length) hint.textContent = 'Generation timings unavailable.';
    for (const s of spans) {
      const line = el('button', trace, null, 'pair-event');
      el('span', line, s.name);
      el('small', line, fmt(s.startMs));
      const axis = el('i', line);
      const bar = el('b', axis);
      bar.style.left = (s.startMs / (max || 1)) * 100 + '%';
      bar.style.width = ((s.endMs - s.startMs) / (max || 1)) * 100 + '%';
      bar.style.background = color(s) || 'var(--accent)';
      line.title = [s.name, s.detail].filter(Boolean).join(' · ');
      line.onclick = () => {
        range.value = String(s.startMs / 1000);
        range.oninput();
        hint.textContent =
          line.title + ' · ' + fmt(s.startMs) + ' → ' + fmt(s.endMs);
      };
    }
  }
}
export function investigationMatches(record, row, layout) {
  return (
    !!record &&
    record.id === row.id &&
    record.layout === layout &&
    record.receipt === row.receipt &&
    !!record.outputHash &&
    record.outputHash === row.outputHash
  );
}

export function checkedRepair(finding, row, rows) {
  const follow = rows.find((candidate) => candidate.id === finding.after?.id);
  if (
    !follow ||
    !investigationMatches(finding.after, follow, 'original') ||
    !sameSubmission(row, follow)
  )
    return;
  return follow;
}

export function checkRegression(before, after) {
  const describe = (a, b) =>
    a == null || b == null
      ? 'Unknown'
      : a === b
        ? a
          ? 'Still passing'
          : 'Still failing'
        : b
          ? 'Recovered'
          : 'Regressed';
  return ['correctness', 'beginner', 'consistency']
    .map(
      (key, i) =>
        ['Code', 'Explanation', 'Agreement'][i] +
        ' · ' +
        describe(before.card[key], after.card[key])
    )
    .join('  /  ');
}

export async function reviewFile() {
  try {
    const response = await fetch('investigations.json', {
      cache: 'no-store',
      redirect: 'error',
      mode: 'same-origin',
    });
    if (!response.ok) return [];
    const file = await response.json();
    return file.version === 1 && Array.isArray(file.items) ? file.items : [];
  } catch {
    return [];
  }
}

export function evidencePanel(row, layout, notes, rows) {
  const box = $('investigation');
  box.replaceChildren();
  const failed = Object.entries(benchmarkChecks(row))
    .filter(([, value]) => value === false)
    .map(([name]) => name);
  const items = notes.filter((n) => investigationMatches(n, row, layout));
  const sources = notes.filter((n) =>
    investigationMatches(n.after, row, layout)
  );
  box.hidden = !(failed.length || items.length || sources.length);
  if (box.hidden) return;
  el(
    'summary',
    box,
    failed.length
      ? 'Investigate · ' + failed.join(' and ')
      : 'Investigation history'
  );
  const requested = query.get('finding');
  if (requested && !query.has('open')) box.open = true;
  const grid = el('div', box, null, 'review-grid');
  const content = el('div', grid);
  if (failed.length > 1) findingLinks(content, failed);
  showFindings(content, failed, requested, items, row, rows);
  const review = items.find((n) => n.frames);
  if (row.frames && review && validId.test(row.receipt)) {
    const gallery = el('div', grid, null, 'proof-frames');
    for (const mode of ['compact', 'expanded'])
      void gradedFrame(gallery, review, mode);
  }
  for (const source of sources) {
    const before = rows.find((r) =>
      investigationMatches(source, r, 'original')
    );
    if (!before || !sameSubmission(before, row)) continue;
    el('p', box, source.change);
    el('a', box, 'Review the original finding').href =
      pairHref({ row: before, layout: 'original' }) +
      '&finding=' +
      encodeURIComponent(source.check);
  }
}

function renderDiagnosis(box, row, note, rows) {
  el('strong', box, note.disposition || 'Unresolved');
  for (const [label, text] of [
    ['Disputed claim', note.claim],
    [note.reviewer, note.assessment],
    ['Diagnosis', note.diagnosis],
    ['Evidence', note.evidence],
    ['Change', note.change],
  ]) {
    if (!text) continue;
    el('h3', box, label);
    el('p', box, text);
  }
  if (note.after) {
    const after = checkedRepair(note, row, rows);
    if (after) {
      el('p', box, checkRegression(row, after), 'regression');
      const links = el('nav', box);
      const next = pairHref({ row: after, layout: 'original' });
      el('a', links, 'After replay').href = next;
      const both = pairHref({ row, layout: 'original' });
      both.searchParams.set('beside', after.id);
      both.searchParams.set('layout', 'original');
      el('a', links, 'Before and after').href = both;
    } else el('p', box, 'Matched repair unavailable in this report.');
  }
  const jump = el('nav', box);
  if (note.point != null && row.clip) {
    const link = el('a', jump, 'Review clip · ' + note.point + ' s');
    const url = new URL(location.href);
    url.searchParams.set('clip', note.point);
    url.searchParams.delete('y');
    url.hash = 'review-media';
    link.href = url;
    link.onclick = (e) => {
      if (e.metaKey || e.ctrlKey) return;
      const media = $('review-media').querySelector('video');
      if (!media) return;
      e.preventDefault();
      media.pause();
      media.currentTime = note.point;
      history.pushState({ inside: true }, '', url);
      media.scrollIntoView({ block: 'center' });
    };
  }
  const answer = el('a', jump, 'Inspect answer');
  answer.href = '#answers';
  if (row.frames) {
    const link = el('a', jump, 'Graded frames');
    link.href = '#review-frames';
  }
}

function showFindings(box, failed, requested, items, row, rows) {
  for (const name of failed) {
    if (requested && failed.includes(requested) && name !== requested) continue;
    const finding = items.find((n) => n.check === name);
    const original =
      name === 'Explanation'
        ? row.reviews?.[0]?.reason || row.review
        : name === 'Code'
          ? studyCodeReason(row)
          : row.agreementReason;
    el('h3', box, name + ' · original assessment');
    el('p', box, original || 'No assessment text recorded.');
    if (finding) renderDiagnosis(box, row, finding, rows);
    else el('p', box, 'Unresolved · No independent investigation recorded.');
  }
}

function findingLinks(box, failed) {
  const links = el('nav', box);
  for (const name of failed) {
    const link = el('a', links, name + ' evidence');
    const url = new URL(location.href);
    url.searchParams.set('finding', name);
    url.searchParams.delete('y');
    url.searchParams.delete('open');
    link.href = url;
  }
}
async function gradedFrame(gallery, review, mode) {
  const figure = el('figure', gallery);
  const label = el(
    'figcaption',
    figure,
    mode === 'compact' ? 'Compact' : 'Expanded'
  );
  const src = 'clips/' + review.receipt + '-' + mode + '.png';
  try {
    const response = await fetch(src, {
      mode: 'same-origin',
      redirect: 'error',
    });
    if (!response.ok) throw Error('Missing frame');
    const blob = await response.blob();
    const digest = new Uint8Array(
      await crypto.subtle.digest('SHA-256', await blob.arrayBuffer())
    );
    if (
      Array.from(digest, (b) => b.toString(16).padStart(2, '0')).join('') !==
      review.frames[mode]
    )
      throw Error('Changed frame');
    const link = el('a', figure);
    link.href = src;
    const image = el('img', link);
    image.alt = 'Reviewed ' + mode + ' frame';
    const url = URL.createObjectURL(blob);
    image.onload = image.onerror = () => URL.revokeObjectURL(url);
    image.src = url;
    await image.decode();
    label.textContent += ' · verified frame';
  } catch {
    label.textContent += ' · frame unavailable or changed';
  }
}

function pairNavigation(root){
  const sections=[...root.querySelectorAll('details')];
  const restore=()=>{
    const fields=new URLSearchParams(location.search);
    const open=fields.get('details')?.split(',')||[];
    sections.forEach((section,i)=>section.open=open.includes(String(i)));
    const anchor=['#side-A','#side-B'].includes(location.hash)?root.querySelector(location.hash):null;
    if(fields.has('y'))scrollTo(0,Number(fields.get('y'))||0);
    else if(anchor)anchor.scrollIntoView();
  };
  const save=(push)=>{
    const url=new URL(location.href);
    const visible=sections.flatMap((section,i)=>section.open?[i]:[]);
    if(visible.length)url.searchParams.set('details',visible.join(','));
    else url.searchParams.delete('details');
    if(scrollY)url.searchParams.set('y',String(Math.round(scrollY)));
    else url.searchParams.delete('y');
    if(url.href!==location.href)history[push?'pushState':'replaceState']({},'',url);
  };
  root.addEventListener('click',event=>{
    if(event.target.closest('summary'))setTimeout(()=>save(true),0);
    const jump=event.target.closest('.pair-nav a');
    if(!jump||event.metaKey||event.ctrlKey)return;
    event.preventDefault();
    const url=new URL(location.href);
    url.hash=jump.hash;
    url.searchParams.delete('y');
    history.pushState({},'',url);
    restore();
  });
  let timer;
  window.addEventListener('scroll',()=>{
    clearTimeout(timer);
    timer=setTimeout(()=>save(false),120);
  },{passive:true});
  history.scrollRestoration='manual';
  window.addEventListener('popstate',restore);
  restore();
}
