let studyExport;
async function readStudies() {
  if (!studyExport)
    studyExport = (async () => {
      const response = await fetch('experiments.json', {
        cache: 'no-store',
        redirect: 'error',
      });
      if (response.status === 404) return [];
      if (!response.ok) throw Error('Experiment report unavailable');
      const { rows } = await response.json();
      if (!Array.isArray(rows)) throw Error('Invalid experiment report');
      return rows;
    })();
  return studyExport;
}

export const deviceName = (d) =>
  ({ ios: 'iOS', browser: 'Browser', android: 'Android' })[d] || cap(d);
export const problemName = (task) =>
  task === 'workers' ? 'Shared workers' : cap(task);
const benchmarkFilterKeys = [
  'date',
  'model',
  'effort',
  'problem',
  'failed',
  'rate',
  'device',
  'order',
];
export function benchmarkFilters() {
  return Object.fromEntries(
    benchmarkFilterKeys.map((k) => [k, params.get('filter-' + k)])
  );
}
function choice(parent, label, key, initial, options) {
  const box = el('label', parent, label);
  const control = el('select', box);
  control.name = 'filter-' + key;
  control.add(new Option(initial, ''));
  for (const [value, name] of options) control.add(new Option(name, value));
  const active = params.get(control.name);
  if (active && ![...control.options].some((o) => o.value === active))
    control.add(new Option(active, active));
  control.value = active || '';
  control.onchange = () =>
    visit(urlFor(view, { [control.name]: control.value }));
  return control;
}
export function filterBar(index) {
  const filters = el('div', main, null, 'bench-filters');
  const tests = index.flatMap((g) => g.tests);
  const [today, yesterday, ...older] = benchmarkDays(tests);
  choice(filters, 'Date (Berlin)', 'date', 'All dates', [
    [today, 'Today'],
    [yesterday, 'Yesterday'],
    ...older.map((date) => [date, prettyDate(date)]),
  ]);
  const options = (xs, label = (v) => v) =>
    [...new Set(xs.filter(Boolean))].sort().map((v) => [v, label(v)]);
  choice(
    filters,
    'Model',
    'model',
    'All',
    options(tests.flatMap((t) => t.models))
  );
  choice(
    filters,
    'Reasoning',
    'effort',
    'Any',
    options(
      tests.map((t) => t.effort),
      cap
    )
  );
  choice(
    filters,
    'Problem',
    'problem',
    'All',
    options(
      tests.map((t) => t.task),
      problemName
    )
  );
  choice(
    filters,
    'Failed check',
    'failed',
    'All',
    options(tests.flatMap((t) => Object.keys(t.checks)))
  );
  choice(filters, 'Failure rate', 'rate', 'Any', [
    ['none', '0%'],
    ['some', '1–99%'],
    ['all', '100%'],
    ['unknown', 'Unscored'],
  ]);
  choice(
    filters,
    'Device',
    'device',
    'All',
    options(
      index.map((g) => g.device),
      deviceName
    )
  );
  go(
    filters,
    'Reset',
    view,
    Object.fromEntries(benchmarkFilterKeys.map((k) => ['filter-' + k, null]))
  );
}
export function benchTable(headings, rows, render) {
  const list = el('div', main, null, 'panel overflow bench-list');
  const grid = el('table', list);
  const headers = el('tr', el('thead', grid));
  for (const name of headings) el('th', headers, name).scope = 'col';
  const body = el('tbody', grid);
  for (const entry of rows) {
    const tr = el('tr', body);
    render(tr, entry);
    [...tr.cells].forEach((td, i) => {
      td.dataset.label = headings[i];
    });
    const link = tr.querySelector('a');
    if (link) {
      tr.classList.add('clickable');
      tr.onclick = (e) => {
        if (
          !e.target.closest('a,button,summary,details') &&
          !getSelection().toString()
        )
          link.click();
      };
    }
  }
  if (!rows.length)
    el('p', list, 'No matches. Try another filter or choose Reset.', 'empty');
  return grid;
}
export function benchCell(row, text, detail, cls) {
  const td = el('td', row, text, cls);
  if (detail) el('small', td, detail);
  return td;
}
export function benchVerdict(tests) {
  const failed = [...new Set(tests.flatMap((t) => t.failed))];
  if (failed.length) return [failed.join(' + '), 'bad'];
  return tests.some((t) => !t.scored) ? ['Unscored', ''] : ['Passed', 'good'];
}
function benchHistoryRow(row, group) {
  const { name, tests, totals, revision, device, source } = group;
  const { scored, failed, rate, recordings: clips, unknown } = totals;
  const tasks = [...new Set(tests.map((t) => problemName(t.task)))];
  const models = [...new Set(tests.flatMap((t) => t.models))].sort();
  benchCell(
    row,
    name,
    timestamp(group, true) +
      '  /  ' +
      (revision?.slice(0, 9) || 'Unknown revision'),
    'bold'
  );
  const problem = benchCell(
    row,
    tasks.length > 2
      ? tasks[0] + ' + ' + (tasks.length - 1) + ' more'
      : tasks.join(', ')
  );
  problem.title = tasks.join(', ');
  benchCell(row, models.join(', '));
  benchCell(row, deviceName(device));
  benchCell(row, tests.length, clips + '/' + tests.length + ' video');
  const [label, cls] = benchVerdict(tests);
  benchCell(
    row,
    scored ? failed + '/' + scored : '—',
    rate == null ? 'Unscored' : Math.round(rate * 100) + '%',
    cls
  );
  benchCell(row, label, unknown && failed ? unknown + ' unscored' : null, cls);
  go(el('td', row), 'View tests  ›', 'tests', {
    benchmark: group.id,
    after: source === 'archive' ? groupName(tests[0].last) : null,
    before: null,
    journeys: params.get('journeys'),
    call: null,
    study: null,
    cause: null,
    scope: null,
  });
}
function otherJourneys(){
  const journeys=recordings.filter(r=>!r.sample?.experiment).map(r=>({...r,sample:{...r.sample,experiment:'Reader journeys',task:r.sample?.task||r.title}}));
  return benchmarkIndex(journeys,[],observations);
}
export async function loadBenchmarks() {
  if(params.has('journeys') && ['history','tests'].includes(view))return {index:otherJourneys()};
  let studies = [];
  try {
    studies = await readStudies();
  } catch (error) {
    studyExport = undefined;
    return {
      index: benchmarkIndex(recordings, [], observations),
      error: error.message,
    };
  }
  return { index: benchmarkIndex(recordings, studies, observations) };
}

function historyHeader(index, items) {
  shell('Reader benchmarks');
  main.classList.add('bench', 'history-list');
  const top = dashboard.querySelector('.topbar .wrap');
  const comparison =
    named.find((n) => experiment(n) === 'Python · verification') ||
    named.find((n) => experiment(n).includes('Python'));
  if (comparison)
    go(
      top,
      'Compare Python runs  →',
      'comparison',
      { after: comparison, benchmark: null, before: null },
      'bench-link'
    );
  const tests = items.flatMap((g) => g.tests);
  const days = tests.map((t) => Date.parse(t.started)).filter(Number.isFinite);
  const span = days.length
    ? [...new Set([day.format(Math.min(...days)), day.format(Math.max(...days))])].join(' – ')
    : '';
  const actions = heading(
    params.has('journeys')?'Other Reader journeys':'Benchmark history',
    [
      plural(items.length, 'benchmark'),
      plural(tests.length, 'test'),
      span,
      'Berlin time',
    ]
      .filter(Boolean)
      .join('   /   ')
  );
  go(
    actions,
    'Overall performance  →',
    'outcomes',
    { scope: null, from: null, to: null, cause: null },
    'primary'
  );
  choice(actions, 'Sort by', 'order', 'Newest first', [
    ['oldest', 'Oldest first'],
  ]);
  filterBar(index);
}
export async function historyView() {

  const token = generation;
  const { index, error } = await loadBenchmarks();
  if (token !== generation) return;
  const items = matchingBenchmarks(index, benchmarkFilters());
  historyHeader(index, items);
  if (error)
    el(
      'p',
      main,
      'Experiment data unavailable. Showing recorded journeys only.',
      'empty'
    );
  const table = benchTable(
    [
      'Benchmark · change',
      'Problem',
      'Models',
      'Device',
      'Tests',
      'Failed',
      'Failed check',
      '',
    ],
    items,
    benchHistoryRow
  );
  localRuns(table);
  el(
    'p',
    main,
    'Failures use the latest answer in each test. The second count under Tests shows available recordings.',
    'bench-note'
  );
  const nav = el('div', main, null, 'bench-related');
  if (named.length) go(nav, 'Benchmark results', 'revisions');
  if (!params.has('journeys') && benchmarkNames.length > named.length)
    go(nav, 'Other Reader journeys', 'history', { journeys: 1 });
  if(params.has('journeys'))go(nav,'Benchmark history','history',{journeys:null,benchmark:null});
  if (index.some((g) => g.source === 'study')) {
    go(nav, 'Compare settings', 'experiments', { study: 'custom', call: null });
    go(nav, 'Investigations', 'experiments', {
      study: 'investigations',
      call: null,
    });
  }
}
export function testReplay(td, t, s, check) {
  const title = t.steps.length > 1 ? step(s.sample || s.card) : 'Replay';
  if (s.sample) {
    if (!s.available && s !== t.last) return;
    if (s.available) el('a', td, title + '  ›').href = replayUrl(s);
    else el('span', td, 'Metrics only');
  } else {
    go(
      td,
      s.clip || t.steps.length > 1 ? title + '  ›' : 'Inspect answer  ›',
      'experiments',
      {
        call: s.id,
        finding: check || Object.keys(benchmarkChecks(s)).find(k=>benchmarkChecks(s)[k]===false),
        reader: 'original',
        study: null,
        candidate: null,
        baseline: null,
      }
    );
  }
}
function testRow(tr, t) {
  const r = t.last;
  const s = r.sample;
  const [label, cls] = benchVerdict([t]);
  benchCell(tr, problemName(t.task), timestamp(t, true), 'bold');
  benchCell(tr, t.models.join(', '), cap(t.effort));
  benchCell(
    tr,
    deviceName(r.device || 'browser'),
    s?.browser ? cap(s.browser) : null
  );
  benchCell(
    tr,
    inputName(s?.mode || r.variant),
    cap(s?.target || r.target || (r.phase ? 'local' : ''))
  );
  benchCell(
    tr,
    step(s || r.card),
    t.steps.length > 1 ? 'Latest of ' + t.steps.length : null
  );
  const verdict = benchCell(
    tr,
    label,
    t.failed.length ? 'Failed check' : null,
    cls
  );
  verdict.title = Object.entries(t.checks)
    .map(
      ([k, v]) => k + ' · ' + (v == null ? 'Unscored' : v ? 'Passed' : 'Failed')
    )
    .join(' / ');
  benchCell(tr, fmt(s ? metrics(r).get(settle) : r.card.completionMs));
  const links = el('td', tr);
  for (const item of [...t.steps].reverse()) testReplay(links, t, item);
}
export async function testView() {
  const token = generation;
  const { index, error } = await loadBenchmarks();
  if (token !== generation) return;
  const id = params.get('benchmark');
  const g = (id ? index : [...index,...otherJourneys()]).find((item) =>
    id
      ? item.id === id
      : item.source === 'archive' && groupName(item.tests[0].last) === selected
  );
  if (!g) {

    shell('Reader benchmarks');
    heading(
      'Benchmark unavailable',
      error || 'This change is missing from this report.'
    );
    return go(main, 'Benchmark history', 'history', {
      benchmark: null,
      after: null,
    });
  }
  const tests = matchingBenchmarks([g], benchmarkFilters())[0]?.tests || [];
  const archived = g.source === 'archive';
  if (archived) selected = groupName(g.tests[0].last);
  shell(g.name, archived);
  main.classList.add('bench');
  const actions = heading(
    g.name,
    [
      g.revision?.slice(0, 9),
      plural(tests.length, 'test'),
      plural(benchmarkTotals(tests).recordings, 'recording'),
      'Latest answer per test',
    ]
      .filter(Boolean)
      .join('   /   ')
  );
  if (archived)
    go(
      actions,
      'View outcomes  →',
      'outcomes',
      { scope: selected, from: null, to: null },
      'primary'
    );
  else
    go(
      actions,
      'Compare settings',
      'experiments',
      { study: 'custom', call: null },
      'secondary'
    );
  if (g.hypothesis) el('p', main, g.hypothesis, 'bench-note');
  filterBar([g]);
  benchTable(
    [
      'Problem · Berlin time',
      'Model · reasoning',
      'Device',
      'Input · target',
      'Submission',
      'Result',
      'Settled',
      'Evidence',
    ],
    tests,
    testRow
  );
  go(main, 'Benchmark history', 'history', { benchmark: null }, 'more');
}
