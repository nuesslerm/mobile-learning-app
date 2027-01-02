const dashboard = $('dashboard');
const testsByGroup = new Map();
for (const run of recordings) {
  const name = groupName(run);
  if (!testsByGroup.has(name)) testsByGroup.set(name, []);
  testsByGroup.get(name).push(run);
}
const benchmarkNames = [...testsByGroup.keys()];
const named = benchmarkNames.filter((name) => testsByGroup.get(name)[0].sample?.experiment);
const experiment = (name) => testsByGroup.get(name)?.[0].sample?.experiment || 'Reader journeys';
const revision = (name) => name.slice(name.lastIndexOf(' · ') + 3).replace(/^(Harness|RCA) /, '');
const cap = (text) => (text ? text[0].toUpperCase() + text.slice(1) : '—');
const inputName = (m) => (m === 'ax' ? 'Text (AX)' : cap(m));
const plural = (n, label) => n + ' ' + label + (n === 1 ? '' : 's');
const clock = new Intl.DateTimeFormat('en-GB', {
  timeZone: 'Europe/Berlin',
  hour: '2-digit',
  minute: '2-digit',
  hourCycle: 'h23',
});
const day = new Intl.DateTimeFormat('en-GB', {
  timeZone: 'Europe/Berlin',
  day: '2-digit',
  month: 'short',
  year: 'numeric',
});
export const berlinDay = new Intl.DateTimeFormat('sv-SE', {
  timeZone: 'Europe/Berlin',
});
function timestamp(r, full = false) {
  const at = Date.parse(r.started);
  return Number.isFinite(at) ? (full ? day.format(at) + '  ' : '') + clock.format(at) : '—';
}
let params, view, selected, main;
function urlFor(route, changes = {}) {
  const url = new URL(location.href);
  url.hash = route;
  for (const [key, value] of Object.entries({
    page: null,
    row: null,
    y: null,
    open: null,
    t: null,
    rate: null,
    reader: null,
    originals: null,
    ...changes,
  })) {
    if (value == null || value === '') url.searchParams.delete(key);
    else url.searchParams.set(key, value);
  }
  if (route === 'experiments' && changes.call) return experimentLink(url);
  return url.href;
}
function experimentLink(url) {
  const target = new URL('rca.html', url);
  for (const key of ['call','reader','t','rate','y','open','finding']) {
    if(url.searchParams.has(key)) target.searchParams.set(key,url.searchParams.get(key));
  }
  return target.href;
}
function go(parent, text, route, changes = {}, cls = '') {
  const a = el('a', parent, text, cls);
  a.href = urlFor(route, changes);
  return a;
}
function replayUrl(r) {
  const url = new URL('rca.html', location.href);
  if (r.sample?.step) url.searchParams.set('press', r.sample.step);
  url.hash = r.id;
  return url.href;
}
function heading(title, caption) {
  document.title = title + ' · Reader benchmarks';
  const top = el('div', main, null, 'title-row');
  const copy = el('div', top);
  el('h1', copy, title).tabIndex = -1;
  if (caption) el('p', copy, caption);
  return el('div', top, null, 'actions');
}
function shell(scope, tabs = false) {
  const header = el('div', dashboard, null, 'topbar');
  const inner = el('div', header, null, 'wrap');
  if (view !== 'history' || params.get('page') || params.get('journeys')) {
    const back = go(
      inner,
      '←  Back',
      ['matrix', 'traces', 'answers'].includes(view)
        ? 'comparison'
        : ['results', 'scope'].includes(view)
          ? 'outcomes'
          : tabs && view !== 'tests'
            ? 'tests'
            : 'history',
      { journeys: null },
      'back'
    );
    if (history.state?.inside)
      back.onclick = (e) => {
        e.preventDefault();
        history.back();
      };
  }
  el('strong', inner, scope);
  if (tabs) {
    const nav = el('nav', inner);
    for (const [key, title] of [
      ['tests', 'Tests'],
      ['comparison', 'Comparison'],
      ['regressions', 'Regressions'],
    ]) {
      const a = go(nav, title, key, { after: selected });
      if (key === view || (key === 'comparison' && ['matrix', 'traces', 'answers'].includes(view)))
        a.setAttribute('aria-current', 'page');
    }
  }
  main = el('main', dashboard, null, 'wrap');
}
function pageTable(head, rows, size, render) {
  const box = el('section', main, null, 'sheet panel');
  const container = el('div', box, null, 'overflow');
  const grid = el('table', container);
  const header = el('tr', el('thead', grid));
  head.forEach((label) => (el('th', header, label).scope = 'col'));
  const total = Math.max(1, Math.ceil(rows.length / size));
  const page = Math.min(total, Math.max(1, parseInt(params.get('page'), 10) || 1));
  const body = el('tbody', grid);
  rows.slice((page - 1) * size, page * size).forEach((item) => {
    const row = el('tr', body);
    render(item, row);
    const a = row.querySelector('td:last-child a') || row.querySelector('a');
    if (a) {
      row.className = 'clickable';
      row.onclick = (e) => {
        if (!e.target.closest('a,button,summary,details') && !getSelection().toString()) a.click();
      };
    }
  });
  if (!rows.length) el('p', container, 'No matching results.', 'empty');
  const bottom = el('div', box, null, 'pages');
  el('span', bottom, 'Page ' + page + ' of ' + total);
  if (total > 1)
    for (let i = 1; i <= total; i++) {
      const a = go(bottom, String(i), view, { page: i });
      if (i === page) a.setAttribute('aria-current', 'page');
    }
}
export function journeyView() {
  shell('Reader benchmarks');
  const journeys = params.has('journeys') || !named.length;
  const items = journeys ? benchmarkNames.filter((n) => !named.includes(n)) : named;
  const actions = heading(
    journeys ? 'Reader journeys' : 'Benchmark history',
    plural(items.length, journeys ? 'group' : 'benchmark') + '   /   Newest first   /   Times in Berlin'
  );
  go(actions, 'Model experiments', 'experiments', { call: null });
  go(actions, 'Overall performance  →', 'outcomes', { scope: null, from: null, to: null }, 'primary');
  if (items.length > 9) {
    const last = Math.ceil(items.length / 9),
      old = Number(params.get('page')) === last;
    go(actions, old ? 'Newest  ↑' : 'Oldest  ↓', 'history', { page: old ? null : last }, 'secondary');
  }
  pageTable(['Benchmark', 'Last test', 'Revision', 'Tests', 'Recordings', ''], items, 9, (name, row) => {
    const tests = testsByGroup.get(name),
      count = tests.filter((r) => r.available).length;
    el('td', row, experiment(name), 'bold');
    el('td', row, timestamp(tests[0], true));
    el('td', row, revision(name));
    el('td', row, tests.length);
    el('td', row, count ? count + ' of ' + tests.length : 'Metrics only');
    go(el('td', row), 'View tests  ›', 'tests', {
      after: name,
      before: name === params.get('after') ? params.get('before') : null,
      search: null,
      cause: null,
    });
  });
  go(main, 'Benchmark results  ›', 'revisions', {}, 'more');
  if (!journeys && named.length < benchmarkNames.length)
    go(main, '  ·  Other Reader journeys', 'history', { journeys: 1 }, 'more');
}
function resultCells(row, r) {
  const s = r.sample;
  const status = score(r);
  el('td', row, status.text, status.cls);
  el('td', row, fmt(r.metrics.get(settle)));
  el('td', row, timestamp(r));
  const td = el('td', row);
  if (r.available) el('a', td, 'Replay  ›').href = replayUrl(r);
  else el('span', td, 'Metrics only');
  row.title = [r.id, r.device, s?.finding].filter(Boolean).join(' · ');
}
export function journeyTests() {
  if (!testsByGroup.has(selected)) return historyView();
  shell(experiment(selected), true);
  const tests = testsByGroup.get(selected);
  const actions = heading(
    experiment(selected),
    [
      revision(selected),
      plural(tests.length, 'test'),
      plural(tests.filter((r) => r.available).length, 'recording'),
      'Latest answer per test',
    ].join('   /   ')
  );
  go(actions, 'View outcomes  →', 'outcomes', { scope: selected, from: null, to: null }, 'primary');
  pageTable(
    ['Task', 'Browser', 'Input', 'Target', 'Submission', 'Answer', 'Settled', 'Berlin', 'Recording'],
    tests,
    10,
    (r, row) => {
      const s = r.sample;
      el('td', row, cap(s?.task || r.title), 'bold');
      el('td', row, cap(s?.browser));
      el('td', row, inputName(s?.mode));
      el('td', row, cap(s?.target));
      const presses = observations(r);
      el('td', row, presses.length === 2 ? 'Both' : s?.step === 1 ? 'First' : step(s));
      const latest = presses.at(-1);
      resultCells(row, { ...latest, metrics: metrics(latest) });
    }
  );
}
function route() {
  params = new URLSearchParams(location.search);
  view = location.hash.slice(1) || 'history';
  if (view === 'experiments' && !params.has('call') && ['code','explanation'].includes(params.get('study'))) {
    params.set('check',cap(params.get('study')));
    params.delete('study');
    view='results';
  }
  if (view === 'experiments' && !['call','study','baseline','candidate'].some(key=>params.has(key))) view='history';
  if (view === 'experiments' && params.has('call')) {
    location.replace(experimentLink(new URL(location.href)));
    return;
  }
  selected = params.get('after') || named[0] || benchmarkNames[0] || '';
  dashboard.replaceChildren();

  const routes = {
    history: historyView,
    experiments: studyView,
    revisions: revisionView,
    regressions: comparisonView,
    comparison: comparisonView,
    matrix: comparisonView,
    traces: comparisonView,
    answers: comparisonView,
    tests: testView,
    outcomes: outcomeView,
    scope: scopeView,
    results: resultsView,
    modes: outcomeView,
    sequences: outcomeView,
  };
  if (Object.hasOwn(routes, view)) return routes[view]();
  else historyView();
}
function savePosition(anchor) {
  history.replaceState(
    {
      ...history.state,
      selection: anchor?.href || history.state?.selection,
      y: scrollY,
      offsets: [...dashboard.querySelectorAll('.overflow')].map((a) => [a.scrollLeft, a.scrollTop]),
    },
    ''
  );
}
let generation = 0,
  restoring = false;
async function resume() {
  const token = ++generation;
  restoring = true;
  await route();
  if (token !== generation) return;
  if (params.has('open')) {
    const open = params.get('open').split(',');
    dashboard.querySelectorAll('details').forEach((item, i) => {
      item.open = open.includes(String(i));
    });
  }
  const media = dashboard.querySelector('video');
  if (media) {
    const time = Number(params.get('t')) / 1000;
    const rate = Number(params.get('rate'));
    if (rate >= 0.25 && rate <= 4) media.playbackRate = rate;
    if (time > 0 && Number.isFinite(time)) media.currentTime = time;
  }
  restoreSelection();
  restoring = false;
  restoreScroll();
}
function restoreScroll() {
  if (params.has('y')) scrollTo(0, Number(params.get('y')) || 0);
  else if (view === 'matrix' && params.has('input') && history.state?.y == null)
    main.querySelector('.matrix-evidence')?.scrollIntoView();
  else if (view === 'answers' && history.state?.y == null)
    main.querySelector('.detail-grid:last-of-type')?.scrollIntoView();
  else if (['sequences', 'modes'].includes(view) && history.state?.y == null)
    main.querySelector('.outcome-grid section:last-child')?.scrollIntoView();
  else scrollTo(0, history.state?.y || 0);
  dashboard
    .querySelectorAll('.overflow')
    .forEach((a, i) => a.scrollTo(...(history.state?.offsets?.[i] || [0, 0])));
}
function syncLocation(push = false) {
  if (restoring) return;
  const url = new URL(location.href);
  const fields = url.searchParams;
  const panels = [...dashboard.querySelectorAll('details')];
  if (panels.length)
    fields.set('open', panels.flatMap((item, i) => (item.open ? [i] : [])).join(',') || 'none');
  const media = dashboard.querySelector('video');
  if (media) {
    fields.set('t', String(Math.round(media.currentTime * 1000)));
    fields.set('rate', String(media.playbackRate));
  }
  if (scrollY) fields.set('y', String(Math.round(scrollY)));
  else fields.delete('y');
  if (url.href !== location.href)
    history[push ? 'pushState' : 'replaceState']({ ...history.state, y: scrollY }, '', url);
}
dashboard.addEventListener('click', (e) => {
  const summary = e.target.closest('summary');
  if (summary)
    setTimeout(() => {
      if (summary.isConnected) syncLocation(true);
    }, 0);
});
for (const event of ['timeupdate', 'seeked', 'pause', 'ratechange'])
  dashboard.addEventListener(
    event,
    (e) => {
      if (e.target.tagName === 'VIDEO') syncLocation();
    },
    true
  );
let scrolling;
window.addEventListener(
  'scroll',
  () => {
    clearTimeout(scrolling);
    const token = generation;
    scrolling = setTimeout(() => {
      if (token === generation) syncLocation();
    }, 120);
  },
  { passive: true }
);
history.scrollRestoration = 'manual';
dashboard.addEventListener('click', (event) => {
  const a = event.target.closest('a');
  if (!a || event.defaultPrevented || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey)
    return;
  savePosition(a.closest('.bench-list') ? a : null);
  if (a.origin !== location.origin || a.pathname !== location.pathname) return;
  event.preventDefault();
  visit(a.href);
});
function visit(url) {
  savePosition();
  const keep = view === 'regressions' && new URL(url).searchParams.has('row');
  history.pushState({ ...(keep ? history.state : {}), inside: true }, '', url);
  void resume();
  main?.querySelector('h1')?.focus({ preventScroll: true });
}
window.addEventListener('pagehide', savePosition);
window.addEventListener('popstate', () => void resume());
window.addEventListener('pageshow', (event) => {
  if (event.persisted) void resume();
});

function restoreSelection() {
  const previous = history.state?.selection;
  if (previous) {
    const link = [...dashboard.querySelectorAll('.bench-list a')].find((a) => a.href === previous);
    link?.setAttribute('aria-current', 'true');
    link?.focus({ preventScroll: true });
  }
}
