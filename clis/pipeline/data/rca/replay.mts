'use strict';
const $ = (id) => document.getElementById(id);
const runs = JSON.parse($('data').textContent);
const video = $('video');
const colors = {
  capture: '#65baff',
  model: '#af9afa',
  stream: '#61dcb8',
  reader: '#f6c777',
  device: '#758ba8',
  error: '#ff889b',
};
const labels = {
  capture: 'Capture',
  model: 'Model',
  stream: 'RCA stream',
  reader: 'Reader',
  device: 'Harness',
  error: 'Failure',
};
const clock = (value) => (value / 1000).toFixed(3) + 's';
const duration = (value) =>
  value < 1000 ? Math.round(value) + 'ms' : (value / 1000).toFixed(2) + 's';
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
const seconds = (ms) =>
  clamp(
    (ms - offset) / 1000,
    Number.isFinite(video.duration) ? video.duration : 0
  );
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
        const detail = [
          'Press ' + (press || 1),
          model,
          'Attempt ' + n,
          s.detail,
        ]
          .filter(Boolean)
          .join(' · ');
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
      if (
        attempt &&
        (s.kind === 'token' || s.kind === 'stream') &&
        s.detail === attempt.model
      ) {
        const text = s.kind === 'token';
        const phase = text ? 'First text' : attempt.route ? 'Decision' : s.name;
        const meaning = text
          ? 'First nonempty text chunk from this call'
          : 'RCA section · ' + phase;
        return {
          ...s,
          call: true,
          name: [attempt.label, phase].filter(Boolean).join(' · '),
          requestId: attempt.id,
          detail: [
            meaning,
            duration(s.startMs - attempt.start) + ' after call start',
            attempt.detail,
          ].join(' · '),
        };
      }
      attempt = undefined;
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
  try {
    const res = await fetch('/requests/' + call.requestId + '.json', {
      cache: 'no-store',
      redirect: 'error',
      mode: 'same-origin',
    });
    if (!res.ok) throw new Error('Missing request');
    const { parts, ...settings } = await res.json();
    if (!dialog.open || call !== selectedCall) return;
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
    if (dialog.open && call === selectedCall)
      box.textContent = 'This private request is unavailable on this machine.';
  }
};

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
        s.failed ? 'Failed' : '',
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
  $('film').style.transform =
    'translateX(' + (-cursor / limit) * $('film').offsetWidth + 'px)';
  let active;
  spans.forEach((s, i) => {
    const on =
      (s.startMs <= cursor && cursor <= Math.max(s.startMs + 40, s.endMs)) ||
      selection === i;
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
  if (video.ended || cursor >= limit) seek(offset);
  selection = undefined;
  const tick = () => {
    cursor = clamp(video.currentTime * 1000 + offset, limit);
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
      if (err.name !== 'AbortError')
        $('detail').textContent = 'Playback unavailable. ' + err.message;
    });
}
function chart() {
  $('rows').replaceChildren();
  $('surface').replaceChildren();
  rows = [];
  bars = [];
  const w = width() * zoom;
  const step = Math.pow(10, Math.floor(Math.log10((limit * 84) / w)));
  const interval =
    [1, 2, 5, 10].find((i) => (i * step * w) / limit >= 72) * step;
  for (
    let t = origin - Math.floor(origin / interval) * interval;
    t < limit;
    t += interval
  ) {
    const tick = make(
      'div',
      $('surface'),
      +((t - origin) / 1000).toFixed(3) + 's'
    );
    tick.className = 'tick';
    tick.style.left = (t * w) / limit + 'px';
  }
  spans.forEach((s, i) => {
    const label = make('button', $('rows'));
    label.title = [s.name, s.detail].filter(Boolean).join(' · ');
    make('span', label, s.name);
    make(
      'small',
      label,
      s.startMs === s.endMs
        ? clock(s.startMs - origin)
        : duration(s.endMs - s.startMs)
    );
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
    source.currentTime = Math.min(
      Math.max(0, source.duration - 0.04),
      seconds(((index + 0.5) * limit) / n)
    );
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
    ['RCA settled', 'settle'],
  ];
  for (const [name, kind] of cards) {
    const event = first(kind);
    const b = make('button', $('metrics'), name);
    b.disabled = !event;
    make('strong', b, event ? duration(event.startMs - origin) : '—');
    b.title =
      event?.detail || (event ? 'Jump to ' + name : 'No observation recorded');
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
  if (location.protocol !== 'file:')
    history.replaceState(null, '', '#' + run.id);
  $('runs').selectedIndex = index;
  $('prev').disabled = index === 0;
  $('next').disabled = index === runs.length - 1;
  $('count').textContent = index + 1 + ' / ' + runs.length;
  $('status').textContent = 'Recording test · ' + run.status;
  $('status').classList.toggle('bad', run.status !== 'pass');
  $('revision').textContent = run.sha?.slice(0, 9) || '';
  $('date').textContent = run.started || '';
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
  const initial =
    first('paint') || first('reader') || first('settle') || first('delta');
  cursor = clamp(initial?.startMs ?? origin, limit);
  $('total').textContent = clock(limit - origin);
  $('seek').max = limit;
  $('note').textContent =
    (run.origin == null
      ? 'Times from harness start. '
      : 'Zero is the first submission. ') +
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
$('prev').onclick = () => selectRun($('runs').selectedIndex - 1);
$('next').onclick = () => selectRun($('runs').selectedIndex + 1);
$('runs').onchange = (e) => selectRun(e.target.selectedIndex);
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
      e.preventDefault();
      let delta = Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : e.deltaY;
      if (e.deltaMode) delta *= e.deltaMode === 1 ? 16 : zone.clientWidth;
      seek(cursor + (delta * limit) / (zoom * Math.max(400, width())));
    },
    { passive: false }
  );
  zone.onpointerdown = (e) => {
    if (e.button !== 0) return;
    zone.setPointerCapture(e.pointerId);
    pause();
    const x = e.clientX - zone.getBoundingClientRect().left;
    if (zone.id === 'track') {
      const row = e.target.dataset.index;
      if (row !== undefined) seek(spans[row].startMs, Number(row));
      else seek(start + x / scale);
    } else if (zone.id === 'strip')
      seek(
        cursor +
          ((x - zone.clientWidth / 2) * limit) /
            Math.max(1, $('film').offsetWidth)
      );
    pointer = { x: e.clientX, at: cursor };
  };
  zone.onpointermove = (e) => {
    if (pointer && zone.hasPointerCapture(e.pointerId)) {
      const ratio =
        zone.id === 'strip'
          ? -limit / Math.max(1, $('film').offsetWidth)
          : limit / (zone.clientWidth * zoom);
      seek(pointer.at + (e.clientX - pointer.x) * ratio);
    }
  };
  zone.onlostpointercapture = () => {
    pointer = undefined;
  };
}
runs.forEach((r) => make('option', $('runs'), r.title + ' · ' + r.device));
selectRun(
  Math.max(
    0,
    runs.findIndex((r) => r.id === location.hash.slice(1))
  )
);
new ResizeObserver(orient).observe($('frame'));
new ResizeObserver(chart).observe($('track'));
