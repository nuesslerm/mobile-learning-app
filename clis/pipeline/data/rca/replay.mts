'use strict';
const $ = (id) => document.getElementById(id);
const archive = JSON.parse($('data').textContent);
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

function navigate(hash) {
  if (location.hash.slice(1) !== hash) {
    history.replaceState(
      {
        ...history.state,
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
    history.pushState({ inside: true }, '', '#' + hash);
  }
  renderRoute();
}

function renderRoute(saved) {
  const hash = location.hash.slice(1);
  const group = [...experiments].find(
    ([name, entries]) => hash === 'compare=' + encodeURIComponent(name) || entries.some((r) => r.id === hash)
  );
  const overview = !group;
  const compareGroup = group && hash.startsWith('compare=');
  const name = group?.[0] ?? experiments.keys().next().value;
  $('recent').open = saved?.recent ?? (overview && archive.length > 2);
  selectGroup(name, hash);
  $('summary').open = saved?.summary ?? (overview || Boolean(compareGroup));
  if (saved) {
    $('recentRuns').scrollTop = saved.recentTop;
    $('cases').parentElement.scrollTop = saved.casesTop;
    $('cases').parentElement.scrollLeft = saved.casesLeft;
    cursor = clamp(saved.cursor, limit);
    selection = saved.selection;
  }
  scrollTo(0, saved?.y || 0);
}

function selectGroup(name, id) {
  runs = experiments.get(name);
  $('experiment').value = name;
  $('runs').replaceChildren();
  runs.forEach((r) => make('option', $('runs'), r.title + ' · ' + r.device + ' · ' + berlinTime(r)));
  compare(runs);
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
    press = 0;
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
      if (s.kind === 'device' && s.name.startsWith('extended_wait_until')) {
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
dialog.onclose = () => $('parts').replaceChildren();
$('inspect').onclick = async () => {
  const call = selectedCall;
  if (!local || !validId.test(call?.requestId)) return;
  pause();
  const box = $('parts');
  box.textContent = 'Loading request…';
  $('source').textContent = call.detail;
  dialog.showModal();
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
    const { parts, ...settings } = await res.json();
    if (!visible()) return;
    box.replaceChildren();
    make('h3', box, 'RCA request settings');
    make('pre', box, JSON.stringify(settings, null, 2));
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
  const canInspect = s?.call && local && validId.test(s.requestId);
  $('inspect').hidden = !canInspect;
  $('unavailable').hidden = !s?.call || canInspect;
  $('unavailable').textContent = local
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

function draw() {
  $('time').textContent = clock(cursor - origin);
  $('seek').value = String(cursor);
  const win = limit / zoom;
  start = clamp(cursor - win / 2, limit - win);
  scale = width() / win;
  $('surface').style.transform = 'translateX(' + -start * scale + 'px)';
  $('cursor').style.left = (cursor - start) * scale + 'px';
  $('film').style.transform = 'translateX(' + (-cursor / limit) * $('film').offsetWidth + 'px)';
  let active;
  spans.forEach((s, i) => {
    const on = (s.startMs <= cursor && cursor <= Math.max(s.startMs + 40, s.endMs)) || selection === i;
    if (on && active === undefined) active = i;
    rows[i].classList.toggle('on', on);
    bars[i].classList.toggle('on', on);
  });
  inspect(selection ?? active);
}
function pause() {
  video.pause();
  cancelAnimationFrame(request);
  $('play').textContent = '▶ Play';
}
function seek(t, selected) {
  pause();
  selection = selected;
  cursor = clamp(t, limit);
  if (video.readyState) video.currentTime = seconds(cursor);
  draw();
}
function play() {
  if (!video.paused) {
    pause();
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
      $('play').textContent = 'Ⅱ Pause';
      tick();
    })
    .catch((err) => {
      if (err.name !== 'AbortError') $('detail').textContent = 'Playback unavailable. ' + err.message;
    });
}
function chart() {
  $('rows').replaceChildren();
  $('surface').replaceChildren();
  rows = [];
  bars = [];
  const w = width() * zoom;
  const step = Math.pow(10, Math.floor(Math.log10((limit * 84) / w)));
  const interval = [1, 2, 5, 10].find((i) => (i * step * w) / limit >= 72) * step;
  for (let t = origin - Math.floor(origin / interval) * interval; t < limit; t += interval) {
    const tick = make('div', $('surface'), +((t - origin) / 1000).toFixed(3) + 's');
    tick.className = 'tick';
    tick.style.left = (t * w) / limit + 'px';
  }
  spans.forEach((s, i) => {
    const label = make('button', $('rows'));
    label.title = [s.name, s.detail].filter(Boolean).join(' · ');
    make('span', label, s.name);
    make('small', label, s.startMs === s.endMs ? clock(s.startMs - origin) : duration(s.endMs - s.startMs));
    label.onclick = () => seek(s.startMs, i);
    rows.push(label);
    const bar = make('div', $('surface'));
    bar.title = label.title;
    bar.dataset.index = i;
    bar.className = 'bar';
    bar.style.setProperty('--color', color(s));
    bar.style.top = 'calc(' + (i + 1) + ' * var(--row) + 10px)';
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
  for (const [name, kind] of cards) {
    const event = first(kind);
    const b = make('button', $('metrics'), name);
    b.disabled = !event;
    make('strong', b, event ? duration(event.startMs - origin) : '—');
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
function selectRun(index) {
  pause();
  run = runs[index];
  const catalog = document.querySelector('a[href="trends.html"]');
  const parent = new URL('trends.html', location.href);
  if (run.sample?.experiment) {
    const revision = run.sample.revision
      ? 'RCA ' + run.sample.revision.slice(0, 9)
      : 'Harness ' + run.sha?.slice(0, 9);
    parent.searchParams.set('after', run.sample.experiment + ' · ' + revision);
    parent.hash = 'tests';
  }
  $('back').href = catalog ? parent.href : run.report || 'report.html';
  $('back').onclick = (e) => {
    if (history.state?.inside || document.referrer.split('?')[0].endsWith('/trends.html')) {
      e.preventDefault();
      history.back();
    }
  };
  $('runs').selectedIndex = index;
  $('prev').disabled = index === 0;
  $('next').disabled = index === runs.length - 1;
  $('count').textContent = index + 1 + ' / ' + runs.length;
  const verdict = outcome(run);
  $('verdict').textContent = 'Answer · ' + verdict.label;
  $('verdict').className = verdict.tone;
  $('reason').textContent = verdict.detail;
  $('reason').hidden = !verdict.detail;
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
  $('missing').hidden = true;
  $('play').disabled = true;
  zoom = 1;
  offset = run.offset ?? 0;
  origin = run.origin ?? 0;
  selection = undefined;
  $('mask').hidden = !run.masked;
  spans = timeline(run);
  limit = Math.max(1, (run.duration || 0) * 1000, ...spans.map((s) => s.endMs));
  const result = Math.max(
    0,
    ...spans.filter((s) => ['settle', 'reader', 'paint', 'review'].includes(s.kind)).map((s) => s.endMs)
  );
  cursor = clamp(Math.max(origin, offset), limit);
  playbackEnd = run.origin != null && result > cursor ? Math.min(limit, result + 1000) : limit;
  $('original').href = run.video;
  $('total').textContent = clock(limit - origin);
  $('seek').max = limit;
  $('note').textContent =
    (run.origin == null ? 'Times from harness start. ' : 'Zero is the first submission. ') +
    (run.offset == null ? 'Video start estimated from harness start. ' : '') +
    'Dashes indicate missing measurements.';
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
  video.src = run.video;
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
  $('play').disabled = false;
  video.currentTime = seconds(cursor);
  thumbnails();
};
video.onended = () => {
  cursor = clamp(video.currentTime * 1000 + offset, limit);
  pause();
  draw();
};
video.onerror = () => {
  $('missing').hidden = false;
  $('play').disabled = true;
};
$('play').onclick = play;
$('speed').onchange = () => {
  video.playbackRate = parseFloat($('speed').value);
};
$('seek').oninput = (e) => seek(Number(e.target.value));
$('prev').onclick = () => navigate(runs[$('runs').selectedIndex - 1].id);
$('next').onclick = () => navigate(runs[$('runs').selectedIndex + 1].id);
$('runs').onchange = (e) => navigate(runs[e.target.selectedIndex].id);
$('zoomIn').onclick = () => {
  zoom = Math.min(16, zoom * 2);
  chart();
};
$('zoomOut').onclick = () => {
  zoom = Math.max(1, zoom / 2);
  chart();
};
$('fit').onclick = () => {
  zoom = 1;
  chart();
};
window.addEventListener('keydown', (e) => {
  if (
    dialog.open ||
    e.target.matches('input,select') ||
    e.ctrlKey ||
    e.altKey ||
    e.metaKey ||
    (e.target.matches('button') && e.key === ' ')
  )
    return;
  if (e.key === ' ') play();
  else if (['ArrowLeft', 'ArrowRight'].includes(e.key))
    seek(cursor + (e.key === 'ArrowLeft' ? -1 : 1) * (e.shiftKey ? 1000 : 100));
  else return;
  e.preventDefault();
});
for (const zone of document.querySelectorAll('.scrub')) {
  zone.addEventListener(
    'wheel',
    (e) => {
      if (e.ctrlKey || e.metaKey) return;
      if (matchMedia('(max-width: 850px)').matches && Math.abs(e.deltaY) > Math.abs(e.deltaX)) return;
      e.preventDefault();
      let delta = Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : e.deltaY;
      if (e.deltaMode) delta *= e.deltaMode === 1 ? 16 : zone.clientWidth;
      seek(cursor + (delta * limit) / (zoom * Math.max(400, width())));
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
      seek(pointer.at + (e.clientX - pointer.x) * ratio);
    }
  };
  zone.onlostpointercapture = () => {
    pointer = undefined;
  };
}
async function traceList() {
  document.querySelector('main').hidden = true;
  $('events').hidden = false;
  const item = archive[0];
  const events = timeline(item);
  for (const e of events) {
    const row = make('details', $('entries'));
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
      if (!local || !validId.test(e.requestId))
        make('small', row, local ? 'Request not recorded.' : 'Private request omitted.');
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

if (new URLSearchParams(location.search).has('trace') && archive.length === 1) void traceList();
else {
  startArchive();
  new ResizeObserver(orient).observe($('frame'));
  new ResizeObserver(chart).observe($('track'));
}
