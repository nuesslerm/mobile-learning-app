'use strict';
const $ = (id) => document.getElementById(id);
const archive = JSON.parse($('data').textContent);
const query = new URLSearchParams(location.search);
let pairedRows, findings;
if (query.has('call')) {
  try {
    const response = await fetch('experiments.json', {cache:'no-store',redirect:'error',mode:'same-origin'});
    if (!response.ok) throw Error('Experiment export unavailable.');
    const { rows } = await response.json();
    pairedRows = rows;
    findings = await reviewFile();
    const item = rows.find(row=>row.id === query.get('call'));
    if (!item) throw Error('Invocation unavailable in this report.');
    if (item.run && !item.clip && archive.some(r=>r.id===item.run)) {
      const url=new URL('rca.html',location.href);
      url.hash=item.run;
      if(Number.isFinite(item.start))url.searchParams.set('at',item.start);
      history.replaceState(null,'',url);
      query.delete('call');
    } else archive.splice(0,archive.length,trialRecording(item,query.get('reader')));
  } catch (error) {
    const main = document.querySelector('main');
    main.replaceChildren($('back'),$('case'));
    $('back').href='trends.html';
    $('case').textContent='Replay unavailable. '+error.message;
    throw error;
  }
}
const berlin = new Intl.DateTimeFormat('en-GB', {
  timeZone: 'Europe/Berlin',
  day: '2-digit',
  month: 'short',
  year: 'numeric',
  hour: '2-digit',
  minute: '2-digit',
  second: '2-digit',
  hourCycle: 'h23',
});
const startedAt = (item) => Date.parse(item.started) || 0;
const berlinTime = (item) =>
  startedAt(item) ? berlin.format(startedAt(item)) + ' Berlin' : 'Time unavailable';
archive.sort((a, b) => startedAt(b) - startedAt(a));
let runs;
const experiments = new Map();
for (const item of archive) {
  const rev = item.sample?.revision || item.sha;
  const name = item.sample
    ? item.sample.experiment + ' · ' + (rev ? rev.slice(0, 12) : 'unknown revision')
    : 'Reader journeys';
  if (!experiments.has(name)) experiments.set(name, []);
  experiments.get(name).push(item);
}
const modes = ['ax', 'screenshot', 'hybrid'];
const displayMode = (mode) => ({ ax: 'AX', screenshot: 'Screenshot', hybrid: 'Hybrid' })[mode] || mode;
function distribution(values) {
  const data = values.filter(Number.isFinite).sort((a, b) => a - b);
  if (!data.length) return '—';
  return (
    duration((data[(data.length - 1) >> 1] + data[data.length >> 1]) / 2) +
    ' / ' +
    duration(data[Math.ceil(0.95 * data.length) - 1]) +
    ' (' +
    data.length +
    ')'
  );
}
function modelWork(pairs) {
  const calls = pairs.flatMap((pair) => pair.flatMap((item) => item.spans.filter((s) => s.kind === 'model')));
  if (!calls.length) return '—';
  const work = calls.reduce((sum, span) => sum + span.endMs - span.startMs, 0);
  return calls.length + ' calls · ' + duration(work);
}

function pressTimes(pairs, kind) {
  return distribution(
    pairs.map(([first]) => {
      const events = first.spans.filter((e) => e.kind === kind);
      if (!events.length || first.origin == null) return;
      return Math.min(...events.map((e) => e.startMs)) - first.origin;
    })
  );
}

function groupCases(items) {
  const cases = new Map();
  for (const item of items) {
    const s = item.sample;
    if (!s || !(s.revision || item.sha) || !modes.includes(s.mode) || ![1, 2].includes(s.step)) continue;
    const id = [s.task, s.browser, s.target, item.device].join(' · ');
    if (!cases.has(id)) cases.set(id, new Map());
    const row = cases.get(id);
    const key = s.mode + s.step;
    row.set(key, row.has(key) ? null : item);
  }
  return cases;
}
function compare(items) {
  const table = $('comparison');
  table.replaceChildren();
  const cases = groupCases(items);
  $('summary').hidden = !cases.size;
  if (!cases.size) return;
  const complete = [...cases.values()].filter((row) =>
    modes.every((mode) => [1, 2].every((step) => typeof row.get(mode + step)?.sample.passed === 'boolean'))
  );
  $('cohort').textContent =
    complete.length +
    ' of ' +
    cases.size +
    ' task and target groups matched across all modes and both presses';
  const columns = (target, headings) => {
    const header = make('tr', make('thead', target));
    for (const title of headings) make('th', header, title);
    return make('tbody', target);
  };
  if (complete.length) {
    const body = columns(table, [
      'Input',
      'First correct',
      'Latest correct',
      'Lost',
      'Recovered',
      'Never correct',
      'First text',
      'Reader observed',
      'Settled',
      'Model work',
    ]);
    for (const mode of modes) {
      const row = make('tr', body);
      const pairs = complete.map((c) => [c.get(mode + 1), c.get(mode + 2)]);
      const count = (test) => pairs.filter(([a, b]) => test(a.sample.passed, b.sample.passed)).length;
      for (const value of [
        displayMode(mode),
        count((a) => a) + ' / ' + pairs.length,
        count((a, b) => b) + ' / ' + pairs.length,
        count((a, b) => a && !b),
        count((a, b) => !a && b),
        count((a, b) => !a && !b),
        pressTimes(pairs, 'token'),
        pressTimes(pairs, 'paint'),
        pressTimes(pairs, 'settle'),
        modelWork(pairs),
      ])
        make('td', row, value);
    }
  }
  const drill = $('cases');
  drill.replaceChildren();
  const body = columns(drill, ['Task · browser · service · Reader', ...modes.map(displayMode)]);
  for (const [title, entries] of [...cases].sort(([a], [b]) => a.localeCompare(b))) {
    const row = make('tr', body);
    make('td', row, title);
    for (const mode of modes) {
      const cell = make('td', row);
      for (const step of [1, 2]) {
        const item = entries.get(mode + step);
        const label = step === 1 ? 'Initial' : 'Follow-up';
        if (!item) {
          make('span', cell, label + (item === null ? ' · Duplicate' : ' · No run'));
          continue;
        }
        const b = runLink(cell, item);
        const result = outcome(item);
        b.textContent = label + ' · ' + result.label;
        b.title = result.detail || result.label;
        b.className = result.tone;
      }
    }
  }
}

function explanation(sample, settled, partial, missing, count) {
  if (sample?.finding) return sample.finding;
  if (missing) return '';
  if (partial) {
    return settled?.detail && !/^failed$/i.test(settled.detail)
      ? settled.detail
      : 'RCA did not finish. No cause was recorded.';
  }
  return sample?.passed === false && !count ? 'The evaluation recorded no failure reason.' : '';
}

function outcome(item) {
  const sample = item.sample;
  const settled = item.spans.find((s) => s.kind === 'settle' && s.failed);
  const partial = settled || sample?.status === 'failed';
  const checks = sample?.checks;
  const count = checks?.total ? checks.passed + '/' + checks.total + ' code checks passed.' : '';
  const missing = sample?.missing?.length ? 'Missing sections: ' + sample.missing.join(', ') + '.' : '';
  const reason = explanation(sample, settled, partial, missing, count);
  const detail = [reason, missing, count].filter(Boolean).join(' ');
  if (partial) return { label: 'Incomplete', tone: 'miss', detail };
  if (sample?.passed === false) return { label: 'Failed', tone: 'miss', detail };
  if (sample?.passed === true) return { label: 'Passed', tone: 'pass', detail };
  return { label: 'Unscored', tone: '', detail };
}

function runLink(parent, item) {
  const link = make('a', parent);
  link.href = '#' + item.id;
  link.onclick = (event) => {
    if (event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
    event.preventDefault();
    navigate(item.id);
  };
  return link;
}

const replayKeys = ['press', 'at', 't', 'event', 'zoom', 'speed', 'open', 'y', 'inspect'];
let routing = false;
function recordReplay(push = false) {
  if (routing || query.has('beside')) return;
  if (!run) {
    if (!$('events').hidden) recordTrace(push);
    return;
  }
  const url = new URL(location.href);
  const fields = url.searchParams;
  for (const key of replayKeys) fields.delete(key);
  if (currentSample?.step) fields.set('press', String(currentSample.step));
  fields.set('t', String(Math.round(cursor - origin)));
  if (selection != null) fields.set('event', String(selection));
  if (zoom !== 1) fields.set('zoom', String(zoom));
  if (video.playbackRate !== 1) fields.set('speed', String(video.playbackRate));
  if (dialog.open) fields.set('inspect', '1');
  saveClip(fields);
  fields.set(
    'open',
    [...document.querySelectorAll('details[open]')]
      .map((node) => node.id)
      .filter(Boolean)
      .join(',') || 'none'
  );
  if (scrollY) fields.set('y', String(Math.round(scrollY)));
  if (url.href !== location.href)
    history[push ? 'pushState' : 'replaceState']({ inside: push || history.state?.inside }, '', url);
}

function saveClip(fields) {
  const review=$('review-media').querySelector('video');
  if (review?.readyState && !review.seeking) fields.set('clip',review.currentTime.toFixed(3));
}
function restorePanels() {
  const fields = new URLSearchParams(location.search);
  if (!fields.has('open')) return;
  const ids = fields.get('open').split(',');
  if(run && ids.includes('logbook') && !$('log-rows').childElementCount) eventRows(run,$('log-rows'));
  for (const node of document.querySelectorAll('details[id]')) node.open = ids.includes(node.id);
}
document.addEventListener('click', (e) => {
  if (e.target.closest('summary')) setTimeout(() => recordReplay(true), 0);
});
let scrollTimer;
window.addEventListener(
  'scroll',
  () => {
    clearTimeout(scrollTimer);
    scrollTimer = setTimeout(() => recordReplay(), 120);
  },
  { passive: true }
);

function navigate(hash) {
  if (location.hash.slice(1) !== hash) {
    history.replaceState(
      {
        ...history.state,
        more: $('more').open,
        recent: $('recent').open,
        summary: $('summary').open,
        y: scrollY,
        recentTop: $('recentRuns').scrollTop,
        casesTop: $('cases').parentElement.scrollTop,
        casesLeft: $('cases').parentElement.scrollLeft,
        cursor,
        selection,
      },
      ''
    );
    const next = new URL(location.href);
    for (const key of replayKeys) next.searchParams.delete(key);
    next.hash = hash;
    history.pushState({ inside: true }, '', next);
  }
  renderRoute();
}

function restoreCursor(fields) {
  if (fields.has('t') && Number.isFinite(+fields.get('t'))) {
    cursor = clamp(origin + Number(fields.get('t')), limit);
    const index = Number(fields.get('event'));
    selection = fields.has('event') && spans[index] ? index : undefined;
  }
  zoom = clamp(Number(fields.get('zoom')), 16) || 1;
  zoom = Math.max(1, zoom);
}
function renderRoute(saved) {
  routing = true;
  if (dialog.open) dialog.close();
  const fields = new URLSearchParams(location.search);
  const rate = Number(fields.get('speed')) || 1;
  $('speed').value = [0.25, 0.5, 1, 2, 4].includes(rate) ? rate + '×' : '1×';
  restoreRun(saved);
  restoreCursor(fields);
  chart();
  seek(cursor, selection, false);
  restorePanels();
  if (fields.has('inspect') && !$('inspect').hidden) $('inspect').click();
  const target=fields.has('call') && ['#review-media','#review-frames','#answers'].includes(location.hash) ? $(location.hash.slice(1)) : null;
  if (target?.tagName==='DETAILS') target.open=true;
  if (target) target.scrollIntoView();
  else if (fields.has('finding')&&!fields.has('y')&&$('investigation').open) $('investigation').scrollIntoView();
  else scrollTo(0, Number(fields.get('y')) || saved?.y || 0);
  routing = false;
}
function restoreRun(saved) {
  const hash = location.hash.slice(1);
  const group = [...experiments].find(
    ([name, entries]) => hash === 'compare=' + encodeURIComponent(name) || entries.some((r) => r.id === hash)
  );
  const overview = !group;
  const compareGroup = group && hash.startsWith('compare=');
  const name = group?.[0] ?? experiments.keys().next().value;
  $('more').open =
    saved?.more ?? (Boolean(compareGroup) || hash === 'latest' || (!hash && archive.length > 1));
  $('recent').open = saved?.recent ?? (overview && archive.length > 2);
  selectGroup(name, hash);
  if (run.trial) $('more').open = false;
  $('summary').open = saved?.summary ?? (overview || Boolean(compareGroup));
  if (saved) {
    $('recentRuns').scrollTop = saved.recentTop;
    $('cases').parentElement.scrollTop = saved.casesTop;
    $('cases').parentElement.scrollLeft = saved.casesLeft;
    cursor = clamp(saved.cursor ?? cursor, limit);
    selection = saved.selection ?? selection;
  }
}

function selectGroup(name, id) {
  runs = experiments.get(name);
  $('experiment').value = name;
  $('runs').replaceChildren();
  runs.forEach((r) => make('option', $('runs'), r.title + ' · ' + r.device + ' · ' + berlinTime(r)));
  if(!runs[0]?.trial) compare(runs);
  selectRun(
    Math.max(
      0,
      runs.findIndex((r) => r.id === id)
    )
  );
}
function startArchive() {
  $('recent').hidden = archive.length <= 1;
  $('recentCount').textContent = 'Latest recordings · ' + archive.length + ' total';
  for (const item of archive.slice(0, 10)) {
    const row = runLink($('recentRuns'), item);
    make('time', row, berlinTime(item)).title = item.started || '';
    make('span', row, item.title + ' · ' + item.device);
    const result = outcome(item);
    const status = make('small', row, [item.sample?.experiment, result.label].filter(Boolean).join(' · '));
    status.className = result.tone;
    row.title = result.detail;
  }
  for (const [group, items] of experiments) {
    const option = make(
      'option',
      $('experiment'),
      group + ' · ' + items.length + ' recordings · ' + berlinTime(items[0])
    );
    option.value = group;
  }
  $('groups').hidden = archive.length === 1 && !archive[0]?.sample;
  $('experiment').onchange = (e) => navigate('compare=' + encodeURIComponent(e.target.value));
  $('latest').onclick = () => navigate('latest');
  history.scrollRestoration = 'manual';
  window.addEventListener('popstate', (event) => renderRoute(event.state));
  renderRoute(history.state);
}

const video = $('video');
const colors = {
  capture: '#65baff',
  model: '#af9afa',
  stream: '#61dcb8',
  reader: '#f6c777',
  review: '#81ded1',
  device: '#758ba8',
  error: '#ff889b',
};
const labels = {
  capture: 'Capture',
  model: 'Model',
  stream: 'RCA stream',
  reader: 'Reader',
  review: 'Review',
  device: 'Harness',
  error: 'Failure',
};
const clock = (value) => (value / 1000).toFixed(3) + 's';
const duration = (value) => (value < 1000 ? Math.round(value) + 'ms' : (value / 1000).toFixed(2) + 's');
const clamp = (x, max) => Math.max(0, Math.min(x, max));
const make = (tag, parent, text = '') => {
  const node = document.createElement(tag);
  node.textContent = text;
  parent.append(node);
  return node;
};
let run,
  spans,
  limit,
  cursor,
  origin,
  playbackEnd,
  offset,
  scale,
  zoom,
  start,
  selection,
  rows,
  bars,
  pointer,
  request,
  preview;
const seconds = (ms) => clamp((ms - offset) / 1000, Number.isFinite(video.duration) ? video.duration : 0);
const first = (kind) => spans.find((s) => s.kind === kind);
const width = () => Math.max(1, $('track').clientWidth);
const color = (s) => colors[s.failed ? 'error' : s.kind] || colors.device;

// Trace producers append each call followed by its own milestones, even for overlapping calls.
function timeline(run) {
  let attempt,
    press = run.trial ? run.sample.step : 0;
  const counts = new Map();
  const order = new Map();
  for (const call of [...run.spans].sort((a, b) => a.startMs - b.startMs)) {
    if (call.kind === 'capture') press++;
    if (call.kind !== 'model') continue;
    const route = call.detail?.includes(' · route · ');
    const group = route ? 'Routing' : call.name.match(/L[0-9]+$/)?.[0];
    const key = [press, group].join('/');
    const n = (counts.get(key) || 0) + 1;
    counts.set(key, n);
    order.set(call, { route, group, n, press });
  }
  return run.spans
    .map((s) => {
      if (s.kind === 'model') {
        const { route, group, n, press } = order.get(s);
        const model = s.name.split(' · ')[0];
        const label = [group, n > 1 ? '#' + n : ''].filter(Boolean).join(' ');
        const detail = ['Press ' + (press || 1), model, 'Attempt ' + n, s.detail].filter(Boolean).join(' · ');
        attempt = {
          model,
          label,
          detail,
          start: s.startMs,
          id: s.requestId,
          route,
        };
        return {
          ...s,
          call: true,
          name: [label, model].filter(Boolean).join(' · '),
          detail,
        };
      }
      if (attempt && (s.kind === 'token' || s.kind === 'stream') && s.detail === attempt.model) {
        const text = s.kind === 'token';
        const phase = text ? 'First text' : attempt.route ? 'Decision' : s.name;
        const meaning = text ? 'First nonempty text chunk from this call' : 'RCA section · ' + phase;
        return {
          ...s,
          call: true,
          name: [attempt.label, phase].filter(Boolean).join(' · '),
          requestId: attempt.id,
          detail: [meaning, duration(s.startMs - attempt.start) + ' after call start', attempt.detail].join(
            ' · '
          ),
        };
      }
      attempt = undefined;
      if (s.kind === 'settle' && s.failed && /^failed$/i.test(s.detail || 'failed'))
        return { ...s, name: 'RCA incomplete', detail: outcome(run).detail };
      if (s.kind === 'device' && !s.detail && s.name.startsWith('extended_wait_until')) {
        return {
          ...s,
          name: 'Wait · ' + s.name.split(':').pop(),
          detail: 'This recording did not retain the wait predicate.',
        };
      }
      return s;
    })
    .sort((a, b) => a.startMs - b.startMs);
}

const local = ['127.0.0.1', 'localhost', '[::1]'].includes(location.hostname);
const validId = /^[a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12}$/i;
const dialog = $('context');
let selectedCall;
dialog.onclose = () => {
  if (!dialog.open) {
    $('parts').replaceChildren();
    recordReplay();
  }
};
$('inspect').onclick = async () => {
  const call = selectedCall;
  if (run.masked || !local || !validId.test(call?.requestId)) return;
  pause();
  const box = $('parts');
  box.textContent = 'Loading request…';
  $('source').textContent = call.detail;
  dialog.showModal();
  recordReplay(true);
  await loadBody(call, box, () => dialog.open && call === selectedCall);
};
async function loadBody(call, box, visible) {
  box.textContent = 'Loading request…';
  try {
    const res = await fetch('/requests/' + call.requestId + '.json', {
      cache: 'no-store',
      redirect: 'error',
      mode: 'same-origin',
    });
    if (!res.ok) throw new Error('Missing request');
    const { parts = [], response, ...settings } = await res.json();
    if (!visible()) return;
    box.replaceChildren();
    make('h3', box, 'RCA request settings');
    make('pre', box, JSON.stringify(settings, null, 2));
    if(response != null){
      make('h3',box,'Recorded response');
      make('pre',box,typeof response==='string'?response:JSON.stringify(response,null,2));
    }
    for (const [i, part] of parts.entries()) {
      make('h3', box, 'Part ' + (i + 1) + ' · ' + (part.mime || part.type));
      if (part.type === 'text') make('pre', box, part.text);
      else if (/^data:image\/(png|jpeg|webp);base64,/.test(part.url)) {
        const image = make('img', box);
        image.alt = 'Image supplied with request';
        image.src = part.url;
      } else make('pre', box, JSON.stringify(part, null, 2));
    }
  } catch {
    if (visible()) box.textContent = 'This private request is unavailable on this machine.';
  }
}

function inspect(index) {
  const s = spans[index];
  selectedCall = s;
  const canInspect = !run.masked && s?.call && local && validId.test(s.requestId);
  $('inspect').hidden = !canInspect;
  $('unavailable').hidden = !s?.call || canInspect;
  $('unavailable').textContent = local && !run.masked
    ? 'Request body not recorded for this call.'
    : 'Private request bodies are excluded from shared replays.';
  $('phase').textContent =
    s && s.startMs !== s.endMs
      ? clock(s.startMs - origin) + ' → ' + clock(s.endMs - origin)
      : clock((s?.startMs ?? cursor) - origin);
  $('active').textContent = s ? s.name : 'Between recorded events';
  $('detail').textContent = s
    ? [
        s.detail,
        s.failed && !s.detail ? 'Failed' : '',
        s.endMs > s.startMs ? duration(s.endMs - s.startMs) : '',
      ]
        .filter(Boolean)
        .join(' · ')
    : 'Select a row for its timing and details.';
}

export const el = (tag, parent, text, cls) => {
  const node = make(tag, parent, text ?? '');
  if (cls) node.className = cls;
  return node;
};
let currentSample, available;
function answerEvidence() {
  const sample = run.firstSample && cursor < run.secondOriginMs ? run.firstSample : run.sample;
  if (currentSample === sample) return;
  currentSample = sample;
  const target = $('answers');
  target.replaceChildren();
  if (!sample) return;
  if (run.firstSample) describeSubmission(sample);
  renderAnswerBlocks(sample,target);
}
function renderAnswerBlocks(sample,target) {
  const saved = available?.steps?.[sample.step];
  const checks = sample.checks;
  const verdict = checks?.total ? checks.passed === checks.total : undefined;
  const row = run.trial?.row ?? {
    card: { correctness: verdict, beginner: saved?.review?.pass },
    answer: saved?.answer,
    reviews: saved?.review ? [saved.review] : [],
    review: 'No independent visual review was recorded for this submission.',
  };
  readerExplanation(target, row);
  const details = target.querySelector('details');
  if (details) details.id = 'explanation';
  readerCode(target, row, run.trial ? studyCodeReason(row) : checkReason(sample));
  if (!routing && details)
    details.open = new URLSearchParams(location.search).get('open')?.split(',').includes(details.id) || false;
}
function checkReason(sample) {
  const checks = sample.checks;
  const score = checks?.total
    ? checks.passed + ' / ' + checks.total + ' checks passed. '
    : 'No code checks recorded. ';
  const missing = sample.missing?.length ? 'Missing ' + sample.missing.join(', ') + '.' : '';
  return score + (sample.finding || missing);
}

async function loadAnswers(item) {
  available = undefined;
  currentSample = undefined;
  $('answers').replaceChildren();
  if (item.masked || !item.video || !item.sample) return;
  const url = new URL('answers.json', new URL(item.video, location.href));
  if (url.origin !== location.origin) return;
  try {
    const response = await fetch(url, { mode: 'same-origin', cache: 'no-store', redirect: 'error' });
    if (!response.ok) return;
    const evidence = await response.json();
    if (item !== run || evidence.run !== item.id) return;
    available = evidence;
    currentSample = undefined;
    answerEvidence();
  } catch {
    // Older reports have only the embedded checks.
  }
}

function draw() {
  answerEvidence();
  $('time').textContent = secondsLabel(cursor - origin);
  $('position').textContent = 'Cursor   ' + secondsLabel(cursor - origin);
  for (const btn of $('presses').children)
    btn.classList.toggle(
      'current',
      (btn.dataset.press === '2') === (run.secondOriginMs != null && cursor >= run.secondOriginMs)
    );

  $('seek').value = String(cursor);
  $('seek').setAttribute('aria-valuetext', $('time').textContent);
  const win = limit / zoom;
  start = clamp(cursor - win / 2, limit - win);
  scale = width() / win;
  $('surface').style.transform = 'translateX(' + -start * scale + 'px)';
  $('cursor').style.left = (cursor - start) * scale + 'px';
  $('film').style.transform = 'translateX(' + (-cursor / limit) * $('film').offsetWidth + 'px)';
  let active;
  spans.forEach((s, i) => {
    const on = (s.startMs <= cursor && cursor <= Math.max(s.startMs + 40, s.endMs)) || selection === i;
    if (on && (active === undefined || s.startMs > spans[active].startMs)) active = i;
    rows[i].classList.toggle('on', on);
    bars[i].classList.toggle('on', on);
  });
  const index = selection ?? active;
  if (index !== undefined && selectedCall !== spans[index]) {
    const chart = $('chart');
    const y = rows[index].getBoundingClientRect().top - chart.getBoundingClientRect().top;
    if (y < 30 || y + 32 > chart.clientHeight) chart.scrollTop += y - chart.clientHeight / 2;
  }
  inspect(index);
}
function pause() {
  video.pause();
  cancelAnimationFrame(request);
  $('play').textContent = '▶ Play';
}
function seek(t, selected, push = true) {
  pause();
  selection = selected;
  cursor = clamp(t, limit);
  if (video.readyState && !run.trial) video.currentTime = seconds(cursor);
  draw();
  recordReplay(push);
}
function play() {
  if (!video.paused) {
    pause();
    cursor = clamp(video.currentTime * 1000 + offset, limit);
    draw();
    recordReplay();
    return;
  }
  if (video.ended || cursor >= playbackEnd) seek(Math.max(origin, offset));
  selection = undefined;
  const tick = () => {
    cursor = clamp(video.currentTime * 1000 + offset, limit);
    if (cursor >= playbackEnd) {
      seek(playbackEnd);
      return;
    }
    draw();
    if (!video.paused) request = requestAnimationFrame(tick);
  };
  video
    .play()
    .then(() => {
      if (video.paused) return;
      $('play').textContent = 'Ⅱ Pause';
      tick();
    })
    .catch((err) => {
      if (err.name !== 'AbortError') $('detail').textContent = 'Playback unavailable. ' + err.message;
    });
}
function chart() {
  selectedCall = undefined;
  $('rows').replaceChildren();
  $('surface').replaceChildren();
  const rowHeader = make('div', $('rows'), 'Event');
  make('span', rowHeader, 'Duration / time');
  rows = [];
  bars = [];
  const w = width() * zoom;
  const step = Math.pow(10, Math.floor(Math.log10((limit * 60) / w)));
  const interval = [1, 1.5, 2, 3, 5, 6, 9, 10].find((i) => (i * step * w) / limit >= 60) * step;
  for (let t = origin - Math.floor(origin / interval) * interval; t < limit; t += interval) {
    const tick = make('div', $('surface'), +((t - origin) / 1000).toFixed(3) + 's');
    tick.className = 'tick';
    tick.style.left = (t * w) / limit + 'px';
    if ((t * w) / limit > w - 35) tick.style.textIndent = '-32px';
  }
  spans.forEach((s, i) => {
    const label = make('button', $('rows'));
    label.title = [s.name, s.detail].filter(Boolean).join(' · ');
    make('span', label, s.name);
    make('small', label, s.startMs === s.endMs ? clock(s.startMs - origin) : duration(s.endMs - s.startMs));
    label.onclick = () => {
      seek(s.startMs, i);
      $('active').scrollIntoView({ block: 'nearest' });
    };
    rows.push(label);
    const bar = make('div', $('surface'));
    bar.title = label.title;
    bar.dataset.index = i;
    bar.className = 'bar';
    bar.style.setProperty('--color', color(s));
    bar.style.top = 'calc(' + (i + 1) + ' * var(--row) + 7px)';
    bar.style.left = (s.startMs * w) / limit + 'px';
    bar.style.width = Math.max(3, ((s.endMs - s.startMs) * w) / limit) + 'px';
    bars.push(bar);
  });
  draw();
}
function sideways(source) {
  const [w, h] = String(run.screen).split('x').map(parseFloat);
  return w > h && source.videoHeight > source.videoWidth;
}
function orient() {
  const frame = $('frame');
  video.style.transform = sideways(video) ? 'rotate(-90deg)' : '';
  video.style.width = sideways(video) ? frame.clientHeight + 'px' : '100%';
  video.style.height = sideways(video) ? frame.clientWidth + 'px' : '100%';
}
function thumbnails() {
  if (preview) {
    preview.onseeked = null;
    preview.removeAttribute('src');
    preview.load();
  }
  const source = document.createElement('video');
  preview = source;
  source.muted = true;
  source.playsInline = true;
  source.preload = 'auto';
  const n = Math.max(10, Math.min(32, Math.ceil(limit / 1700)));
  const film = $('film');
  film.replaceChildren();
  const tiles = Array.from({ length: n }, () => {
    const canvas = make('canvas', film);
    canvas.width = 216;
    canvas.height = 108;
    return canvas;
  });
  let index = 0;
  const capture = () => {
    if (preview !== source || index >= n) return;
    source.currentTime = Math.min(Math.max(0, source.duration - 0.04), seconds(((index + 0.5) * limit) / n));
  };
  source.onloadedmetadata = capture;
  source.onseeked = () => {
    const canvas = tiles[index++];
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    ctx.translate(108, 54);
    const rotated = sideways(source);
    if (rotated) ctx.rotate(-Math.PI / 2);
    const factor = Math.min(
      (rotated ? 108 : 216) / source.videoWidth,
      (rotated ? 216 : 108) / source.videoHeight
    );
    const w = source.videoWidth * factor,
      h = source.videoHeight * factor;
    ctx.drawImage(source, -w / 2, -h / 2, w, h);
    capture();
  };
  source.src = run.video;
  draw();
}
function metrics() {
  $('metrics').replaceChildren();
  const sampled = first('reader');
  const cards = [
    ['First model text', 'token'],
    ['First RCA delta', 'delta'],
    first('paint')
      ? ['Reader observed', 'paint']
      : [sampled ? 'Reader sampled' : 'Reader observed', 'reader'],
    [first('settle')?.failed ? 'RCA incomplete' : 'RCA settled', 'settle'],
  ];
  if (run.trial) cards.splice(1,3,['Code parsed','stream'],['CLI complete','completion'],['Reader observed','paint']);
  const staged = run.trial?.row.stages?.some(s => s.state);
  if (staged) cards.splice(2,2,['Explanation parsed','stream'],['Stages complete','completion']);
  for (const [name, kind] of cards) {
    const event = staged && kind === 'stream' ? spans.find(s => s.name === name) : first(kind);
    const b = make('button', $('metrics'), name);
    b.disabled = !event;
    b.classList.toggle('miss', Boolean(event?.failed));
    make('strong', b, event ? secondsLabel(event.startMs - origin) : '—');
    b.title = event?.detail || (event ? 'Jump to ' + name : 'No observation recorded');
    if (event) b.onclick = () => seek(event.startMs, spans.indexOf(event));
  }
}
function legend() {
  $('legend').replaceChildren();
  for (const [key, name] of Object.entries(labels)) {
    if (key !== 'error' && !spans.some((s) => s.kind === key)) continue;
    if (key === 'error' && !spans.some((s) => s.failed)) continue;
    make('span', $('legend'), name).style.setProperty('--color', colors[key]);
  }
}
function secondsLabel(ms) {
  return (ms / 1000).toFixed(2) + ' s';
}
function renderEvidence() {
  const sample = run.sample;
  const title = (t) => (t ? t[0].toUpperCase() + t.slice(1) : '');
  const task = title(sample?.task) || run.title;
  $('crumb').textContent = [sample?.experiment, task, 'Replay'].filter(Boolean).join('   /   ');
  $('case').textContent = [task, title(sample?.browser), displayMode(sample?.mode), title(sample?.target)]
    .filter(Boolean)
    .join('   /   ');
  $('axis').textContent = run.origin == null ? 'Seconds from harness start' : 'Seconds from first submission';
  $('eventsCount').textContent = spans.length + ' events';
  const models = $('models');
  models.replaceChildren();
  const calls = spans.filter((s) => s.kind === 'model');
  $('calls').textContent = calls.length + (calls.length === 1 ? ' call' : ' calls');
  for (const s of calls) {
    const btn = make('button', models);
    make('strong', btn, s.name + '   ·   ' + duration(s.endMs - s.startMs));
    make('span', btn, s.detail);
    btn.onclick = () => {
      seek(s.startMs, spans.indexOf(s));
      $('active').scrollIntoView({ block: 'nearest' });
    };
  }
  if (!calls.length) make('p', models, 'No model requests recorded.');
  pressCheckpoints(sample);
}
function pressCheckpoints(sample) {
  const target = $('presses');
  target.replaceChildren();
  const requested = Number(new URLSearchParams(location.search).get('press')) || sample?.step;
  for (const result of [run.firstSample, sample].filter(Boolean)) {
    const follow = result.step === 2;
    const within = spans.filter(
      (s) => run.secondOriginMs == null || s.startMs >= run.secondOriginMs === follow
    );
    const checkpoint =
      within.find((s) => s.kind === 'reader') ||
      within.find((s) => s.kind === 'settle') ||
      within.find((s) => s.kind === 'capture');
    const btn = make('button', target, follow ? 'Follow-up' : 'First submission');
    const c = result.checks;
    const verdict = outcome({ sample: result, spans: within });
    btn.dataset.press = follow ? '2' : '1';
    const label = make(
      'strong',
      btn,
      verdict.label + (c?.total ? '   ·   ' + c.passed + '/' + c.total + ' checks' : '')
    );
    label.className = verdict.tone;
    btn.title = verdict.detail;
    btn.disabled = !checkpoint;
    if (checkpoint) {
      btn.onclick = () => seek(checkpoint.startMs, spans.indexOf(checkpoint));
      if (requested === result.step) {
        cursor = clamp(checkpoint.startMs, limit);
        selection = spans.indexOf(checkpoint);
      }
    }
  }
  $('chart').scrollTop = 0;
}
function describeSubmission(sample) {
  const follow = sample === run.sample;
  const verdict = outcome({
    ...run, sample,
    spans: run.spans.filter((s) => run.secondOriginMs == null || (s.startMs >= run.secondOriginMs) === follow),
  });
  const label = run.firstSample ? follow ? 'Follow-up' : 'First submission' : 'Answer';
  $('verdict').textContent = label + ' · ' + verdict.label;
  $('verdict').className = verdict.tone;
  $('reason').textContent = verdict.detail;
  $('reason').hidden = !verdict.detail;
}
function describeRun(index) {
  const catalog = document.querySelector('a[href="trends.html"]');
  const parent = new URL('trends.html', location.href);
  parent.searchParams.set('after', groupName(run));
  parent.hash = 'tests';
  if (!run.sample?.experiment) parent.searchParams.set('journeys', '1');
  const destination=query.get('return');
  const shared=destination && /^[?#]/.test(destination)?new URL('trends.html'+destination,location.href):null;
  $('back').href = shared?.href || (catalog ? parent.href : run.report || 'report.html');
  $('back').onclick = (e) => {
    if (
      !history.state?.inside && (history.length > 1 && document.referrer.split('?')[0].endsWith('/trends.html'))
    ) {
      e.preventDefault();
      history.back();
    }
  };
  $('runs').selectedIndex = index;
  $('prev').disabled = index === 0;
  $('next').disabled = index === runs.length - 1;
  $('count').textContent = index + 1 + ' / ' + runs.length;
  describeSubmission(run.sample);
  $('status').textContent = 'Harness · ' + run.status;
  $('status').classList.toggle('bad', run.status !== 'pass');
  $('revision').textContent = [
    run.sample?.revision && 'RCA ' + run.sample.revision.slice(0, 9),
    run.sha && 'Harness ' + run.sha.slice(0, 9),
  ]
    .filter(Boolean)
    .join(' · ');
  $('date').textContent = berlinTime(run);
  $('date').title = run.started || '';
  $('id').textContent = run.id;
  $('device').textContent = run.device;
  $('report').hidden = !run.report;
  if (run.report) $('report').href = run.report;
}
function selectRun(index) {
  pause();
  run = runs[index];
  void loadAnswers(run);
  describeRun(index);
  $('missing').hidden = true;
  $('play').disabled = true;
  zoom = 1;
  offset = run.offset ?? 0;
  origin = run.origin ?? 0;
  selection = undefined;
  $('mask').hidden = !run.masked;
  spans = timeline(run).sort((a, b) => Number(a.kind === 'device') - Number(b.kind === 'device'));
  limit = Math.max(1, (run.duration || 0) * 1000, ...spans.map((s) => s.endMs));
  const result = Math.max(
    0,
    ...spans.filter((s) => ['settle', 'reader', 'paint', 'review'].includes(s.kind)).map((s) => s.endMs)
  );
  cursor = clamp(Math.max(origin, offset), limit);
  playbackEnd = run.origin != null && result > cursor ? Math.min(limit, result + 1000) : limit;
  $('original').hidden = !run.video;
  $('original').href = run.video || '';
  $('total').textContent = '/  ' + secondsLabel(limit - origin);
  $('seek').max = limit;
  $('note').textContent =
    (run.origin == null ? 'Times from harness start. ' : 'Zero is the first submission. ') +
    (run.offset == null ? 'Video start estimated from harness start. ' : '') +
    'Dashes indicate missing measurements.';
  renderEvidence();
  if (run.trial) renderTrial(run.trial);
  const logs=$('log-rows');
  logs.replaceChildren();
  $('logbook').ontoggle=()=>{
    if($('logbook').open && !logs.childElementCount) eventRows(run,logs);
  };
  const at = new URLSearchParams(location.search).get('at');
  if (at !== null) {
    const index = spans.findIndex((s) => s.kind === 'model' && s.startMs === Number(at));
    if (index >= 0) {
      cursor = clamp(spans[index].startMs, limit);
      selection = index;
    }
  }
  legend();
  $('film').replaceChildren();
  metrics();
  chart();
  if (preview) {
    preview.onseeked = null;
    preview.removeAttribute('src');
    preview.load();
    preview = undefined;
  }
  if (run.trial) $('frame').hidden=true;
  else if (run.video) video.src = run.video;
  else {
    video.removeAttribute('src');
    video.load();
    $('missing').hidden = false;
  }
  video.playbackRate = parseFloat($('speed').value);
  document.title = run.title + ' · Reader replay';
}
Object.assign(colors, {
  token: colors.model,
  delta: colors.stream,
  settle: colors.stream,
  paint: colors.reader,
});
video.onloadedmetadata = () => {
  orient();
  playbackEnd = Math.min(playbackEnd, offset + video.duration * 1000);
  $('play').disabled = false;
  video.playbackRate = parseFloat($('speed').value);
  video.currentTime = seconds(cursor);
  thumbnails();
};
video.onended = () => {
  cursor = clamp(video.currentTime * 1000 + offset, limit);
  pause();
  draw();
  recordReplay();
};
video.onerror = () => {
  $('missing').hidden = false;
  $('original').hidden = true;
  $('play').disabled = true;
};
$('play').onclick = play;
$('speed').onchange = () => {
  video.playbackRate = parseFloat($('speed').value);
  recordReplay(true);
};
video.ontimeupdate = () => {
  if (!video.paused) recordReplay();
};
$('seek').oninput = (e) => seek(Number(e.target.value), undefined, false);
$('prev').onclick = () => navigate(runs[$('runs').selectedIndex - 1].id);
$('next').onclick = () => navigate(runs[$('runs').selectedIndex + 1].id);
$('runs').onchange = (e) => navigate(runs[e.target.selectedIndex].id);
$('zoomIn').onclick = () => {
  zoom = Math.min(16, zoom * 2);
  chart();
  recordReplay(true);
};
$('zoomOut').onclick = () => {
  zoom = Math.max(1, zoom / 2);
  chart();
  recordReplay(true);
};
$('fit').onclick = () => {
  zoom = 1;
  chart();
  recordReplay(true);
};
window.addEventListener('keydown', (e) => {
  if (
    query.has('beside') || dialog.open ||
    e.target.matches('input,select,video') ||
    e.ctrlKey ||
    e.altKey ||
    e.metaKey ||
    (e.target.matches('button') && e.key === ' ')
  )
    return;
  if (e.key === ' ' && !run.trial) play();
  else if (['ArrowLeft', 'ArrowRight'].includes(e.key))
    seek(cursor + (e.key === 'ArrowLeft' ? -1 : 1) * (e.shiftKey ? 1000 : 100));
  else return;
  e.preventDefault();
});
for (const zone of document.querySelectorAll('.scrub')) {
  zone.addEventListener(
    'wheel',
    (e) => {
      if (e.ctrlKey || e.metaKey || (zone.id === 'track' && Math.abs(e.deltaY) > Math.abs(e.deltaX))) return;
      if (matchMedia('(max-width: 850px)').matches && Math.abs(e.deltaY) > Math.abs(e.deltaX)) return;
      e.preventDefault();
      let delta = Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : e.deltaY;
      if (e.deltaMode) delta *= e.deltaMode === 1 ? 16 : zone.clientWidth;
      seek(cursor + (delta * limit) / (zoom * Math.max(400, width())), undefined, false);
    },
    { passive: false }
  );
  zone.onpointerdown = (e) => {
    if (e.button !== 0 || !e.isPrimary) return;
    zone.setPointerCapture(e.pointerId);
    pointer = {
      x: e.clientX,
      y: e.clientY,
      at: cursor,
      row: e.target.dataset.index,
      dragging: false,
    };
  };
  zone.onpointerup = (e) => {
    if (!pointer || !zone.hasPointerCapture(e.pointerId) || pointer.dragging) return;
    const x = e.clientX - zone.getBoundingClientRect().left;
    if (zone.id === 'track') {
      const row = pointer.row;
      if (row !== undefined) seek(spans[row].startMs, Number(row));
      else seek(start + x / scale);
    } else if (zone.id === 'strip')
      seek(cursor + ((x - zone.clientWidth / 2) * limit) / Math.max(1, $('film').offsetWidth));
    else pause();
  };
  zone.onpointermove = (e) => {
    if (pointer && zone.hasPointerCapture(e.pointerId)) {
      if (!pointer.dragging && Math.abs(e.clientX - pointer.x) < Math.max(5, Math.abs(e.clientY - pointer.y)))
        return;
      pointer.dragging = true;
      const ratio =
        zone.id === 'strip' ? -limit / Math.max(1, $('film').offsetWidth) : limit / (zone.clientWidth * zoom);
      seek(pointer.at + (e.clientX - pointer.x) * ratio, undefined, false);
    }
  };
  zone.onlostpointercapture = () => {
    pointer = undefined;
  };
}
function recordTrace(push) {
  const url = new URL(location.href);
  url.searchParams.set(
    'open',
    [...$('entries').children].flatMap((node, i) => (node.open ? [i] : [])).join(',') || 'none'
  );
  url.searchParams.set('y', String(Math.round(scrollY)));
  if (url.href !== location.href) history[push ? 'pushState' : 'replaceState']({}, '', url);
}
function restoreTrace() {
  const fields = new URLSearchParams(location.search);
  const open = (fields.get('open') || '').split(',');
  [...$('entries').children].forEach((node, i) => {
    node.open = open.includes(String(i));
  });
  scrollTo(0, Number(fields.get('y')) || 0);
}
function traceList() {
  document.querySelector('main').hidden = true;
  $('events').hidden = false;
  eventRows(archive[0], $('entries'));
}
function eventRows(item, target) {
  const events = timeline(item);
  for (const [index,e] of events.entries()) {
    const row = make('details', target);
    row.id='log-'+index;
    const title = [
      clock(e.startMs - (item.origin || 0)),
      e.kind,
      e.name,
      e.failed && !e.detail ? 'Failed' : '',
      e.endMs > e.startMs ? duration(e.endMs - e.startMs) : '',
    ]
      .filter(Boolean)
      .join(' · ');
    make('summary', row, title);
    make('p', row, e.detail || 'No further details recorded.');
    if (e.call && e.kind === 'model') {
      if (item.masked || !local || !validId.test(e.requestId))
        make('small', row, local && !item.masked ? 'Request not recorded.' : 'Private request omitted.');
      else {
        const container = make('div', row);
        row.ontoggle = () => {
          if (!row.open) container.replaceChildren();
          else void loadBody(e, container, () => row.open);
        };
      }
    }
  }
}

if (query.has('beside') && archive[0]?.trial) {
  displayPair(pairedRows,archive[0]);
} else if (query.has('trace') && archive.length === 1) {
  traceList();
  restoreTrace();
  window.addEventListener('popstate', restoreTrace);
} else {
  startArchive();
  new ResizeObserver(orient).observe($('frame'));
  new ResizeObserver(chart).observe($('track'));
}

function renderTrial({row,version,meta,model,hasUpdated,hasPreview}) {
  const panel=$('trial');
  panel.replaceChildren();
  panel.hidden=false;
  if(!query.has('return'))$('back').href='trends.html#history';
  $('status').className='';
  $('status').textContent=row.reused?'Reused result':row.recorded?'Recorded control':'Experiment';
  $('eventsCount').textContent=spans.length+' events';
  $('crumb').textContent=[run.sample.experiment, 'Replay'].join('   /   ');
  $('case').textContent=[row.task==='workers'?'Shared workers':run.title[0].toUpperCase()+run.title.slice(1),displayMode(row.variant),row.card.step===1?'Initial':'Follow-up'].join('   /   ');
  $('note').textContent='Generation time starts at invocation. Missing observations are shown as dashes.';
  $('axis').textContent='Seconds from invocation';
  $('presses').hidden=true;
  $('latest').hidden=true;
  $('groups').hidden=true;
  document.querySelector('.choose').hidden=true;
  $('filmstrip').hidden=true;
  const toolbar=document.querySelector('.toolbar');
  toolbar.prepend($('time'),$('total'));
  document.querySelector('.waterfall').append(toolbar);
  $('chart').style.height='auto';
  $('chart').style.maxHeight='420px';
  $('play').hidden=true;
  $('speed').hidden=true;
  const copy=make('div',panel);
  make('strong',copy,model);
  make('p',copy,meta);
  if(row.stages?.some(s=>s.state)){
    copy.id='trial-stages';
    const timing=(label,t)=>label+' '+(Number.isFinite(t)?t+' ms':'—');
    make('p',copy,row.reused?'Reused stages excluded from fresh latency':
      [timing('Code parsed',row.codeAvailableMs),timing('Explanation parsed',row.explanationAvailableMs)].join(' · '));
    for(const s of row.stages){
      const title=make('strong',copy,s.id+' · '+s.model+' · '+s.parameters.effort);
      const note=[s.reused?'Reused':s.state];
      if(s.attempts){
        note.push(timing('Queue',s.queueMs),timing('First text',s.firstMs),timing('End',s.endMs),
          s.retries+' retries',s.tokens==null?'Tokens unknown':s.tokens+' tokens');
        if(s.cost!=null) note.push('$'+s.cost);
      }
      make('p',copy,note.join(' · '));
      title.title=s.prompt;
    }
  }
  const controls=make('label',panel,'Reader rendering');
  const select=make('select',controls);
  for(const [key,name,offered] of [['original','Original',true],['updated','Revised layout',hasUpdated],['preview','Preview · unscored',hasPreview]]){
    if(offered) select.add(new Option(name,key,false,key===version));
  }
  select.disabled=select.length===1;
  select.onchange=()=>{
    const url=new URL(location.href);
    url.searchParams.set('reader',select.value);
    for(const key of ['open','inspect','y','clip'])url.searchParams.delete(key);
    location.assign(url);
  };
  const aside=make('a',panel,'Side by side →');
  aside.id='side-by-side';
  const link=new URL(location.href);
  link.searchParams.set('beside','nearest');
  aside.href=link;
  showRendering(row,version);
  evidencePanel(row,version,findings,pairedRows);
}

function showRendering(row,version){
  const area=$('review-media');
  area.hidden=false;
  area.replaceChildren();
  const base='clips/'+row.receipt+(version==='original'?'':'-'+version);
  if(!validId.test(row.receipt)||(!row.clip&&!row.frames)){
    make('p',area,'No Reader recording for this submission.');
    return;
  }
  if(row.clip){
    const player=make('video',area);
    player.controls=true;
    player.playsInline=true;
    player.preload='metadata';
    player.setAttribute('aria-label','Recorded Reader rendering');
    if(row.frames)player.poster=base+'-compact.png';
    player.onerror=()=>player.replaceWith(document.createTextNode('Reader recording unavailable.'));
    const clip=Number(new URL(location.href).searchParams.get('clip'));
    player.onpause=player.onseeked=()=>{if(player.isConnected&&!routing)recordReplay()};
    if(clip>0)player.onloadedmetadata=()=>{player.currentTime=Math.min(clip,player.duration)};
    player.src=base+'.mp4';
  }
  make('p',area,'Recorded after generation. The waterfall measures the model call separately.');
  if(!row.frames)return;
  const frames=make('details',area);
  frames.id='review-frames';
  make('summary',frames,version==='preview'?'Unscored preview frames':'Compact and expanded frames');
  for(const mode of ['compact','expanded']){
    const link=make('a',frames);
    const img=make('img',link);
    img.alt=mode+' Reader view';
    img.loading='lazy';
    img.onerror=()=>link.replaceWith(document.createTextNode(mode+' frame unavailable.'));
    link.href=img.src=base+'-'+mode+'.png';
  }
}
