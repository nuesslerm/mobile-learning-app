const $ = (id) => document.getElementById(id);
const recordings = JSON.parse($('data').textContent).sort(
  (a, b) => Date.parse(b.started) - Date.parse(a.started)
);
const archive = recordings.flatMap(observations);
const time = new Intl.DateTimeFormat('en-GB', {
  timeZone: 'Europe/Berlin',
  day: '2-digit',
  month: 'short',
  hour: '2-digit',
  minute: '2-digit',
  second: '2-digit',
  hourCycle: 'h23',
});
const when = (r) => {
  const started = Date.parse(r.started);
  return Number.isFinite(started) ? time.format(started + (r.origin ?? 0)) : '—';
};
const groups = new Map();
for (const r of archive) {
  r.metrics = metrics(r);
  const name = groupName(r);
  if (!groups.has(name)) groups.set(name, []);
  groups.get(name).push(r);
}
const fmt = (ms) => (Number.isFinite(ms) ? (ms / 1000).toFixed(2) + ' s' : '—');
const pct = (n) => (Number.isFinite(n) ? n.toFixed(1) + '%' : '—');
const share = (x) => (x.count ? pct(x.rate) + ' · ' + x.passed + '/' + x.count : '—');
const quantile = (rows, name, p) =>
  percentile(
    rows.map((r) => r.metrics.get(name)),
    p
  );
const settle = 'RCA settled';
function el(tag, parent, text, cls) {
  const node = document.createElement(tag);
  if (text != null) node.textContent = text;
  if (cls) node.className = cls;
  parent.append(node);
  return node;
}
function diff(a, b, higher = false) {
  if (!Number.isFinite(a) || !Number.isFinite(b)) return '—';
  const d = b - a;
  const amount = higher ? d.toFixed(1) + ' pp' : fmt(d);
  return {
    text: (d > 0 ? '+' : '') + amount,
    cls: d === 0 ? '' : d > 0 === higher ? 'good' : 'bad',
  };
}
function tile(parent, label, value, caption) {
  const card = el('article', parent);
  el('small', card, label);
  el('strong', card, value?.text ?? value, value?.cls);
  el('small', card, caption);
}
function table(id, heads, rows, empty = 'No matching measurements') {
  const target = $(id);
  target.replaceChildren();
  if (!rows.length) return el('div', target, empty, 'empty');
  const grid = el('table', target);
  const header = el('tr', el('thead', grid));
  for (const name of heads) el('th', header, name).scope = 'col';
  const body = el('tbody', grid);
  for (const row of rows) {
    const tr = el('tr', body);
    for (const v of row) {
      const col = el('td', tr, null, v?.cls);
      if (typeof v?.link === 'string') el('a', col, v.text).href = v.link;
      else col.textContent = v?.text ?? v;
      if (v?.fill != null) col.style.setProperty('--fill', v.fill + '%');
    }
  }
}
function score(r) {
  const sample = r.sample;
  if (sample?.status === 'failed' || r.spans.some((s) => s.kind === 'settle' && s.failed))
    return { text: 'Incomplete', cls: 'bad' };
  if (sample?.passed === true) return { text: 'Passed', cls: 'good' };
  if (sample?.passed === false) return { text: 'Failed', cls: 'bad' };
  return { text: 'Unscored' };
}
function why(r) {
  const s = r.sample;
  return (
    [
      s?.finding,
      s?.missing?.length && 'Missing ' + s.missing.join(', ') + '.',
      s?.checks?.total && s.checks.passed + '/' + s.checks.total + ' code checks passed.',
    ]
      .filter(Boolean)
      .join(' ') || (score(r).cls === 'bad' ? 'No reason recorded.' : '—')
  );
}
const step = (s) => (s?.step === 1 ? 'Initial' : s?.step === 2 ? 'Follow-up' : '—');
const mode = (s) => labels[modes.indexOf(s?.mode)] || '—';
function link(r) {
  const text = r.sample ? [r.sample.task, r.sample.browser, r.sample.target, r.device].join(' · ') : r.title;
  return r.available ? { text, link: 'rca.html#' + r.id } : text;
}
function runDetails(rows) {
  const q = $('search').value.toLowerCase();
  const filtered = rows
    .filter((r) => !$('cause').value || failureCause(r.sample) === $('cause').value)
    .filter((r) => [r.sample?.task, r.title, r.id, groupName(r)].join(' ').toLowerCase().includes(q));
  $('detailCount').textContent = filtered.length + (filtered.length === 1 ? ' result' : ' results');
  table(
    'details',
    [
      'Task · source · target · device',
      'Berlin',
      'Input',
      'Press',
      'Answer',
      'Settled',
      'Experiment · revision',
      'Result details',
    ],
    filtered.map((r) => [
      link(r),
      when(r),
      mode(r.sample),
      step(r.sample),
      score(r),
      fmt(r.metrics.get(settle)),
      groupName(r),
      why(r),
    ])
  );
}
const filters = ['mode', 'target', 'press', 'device', 'browser'];
function included(r) {
  return filters.every(
    (k) =>
      !$(k).value || $(k).value === String(k === 'device' ? r.device : r.sample?.[k === 'press' ? 'step' : k])
  );
}
function compareInputs(rows) {
  const data = sequences(rows);
  $('modeCoverage').textContent =
    data.complete +
    ' of ' +
    data.total +
    ' candidate groups have all six scores on the same target, browser and Reader. Select both presses and all inputs for complete groups.';
  table(
    'sequences',
    ['Input', 'Initial', 'Follow-up', 'Recovered', 'Lost', 'Neither passed', 'Calls', 'Call time'],
    data.complete
      ? data.rows.map((r, i) => [
          labels[i],
          share(r.first),
          share(r.last),
          r.recovered,
          r.lost,
          r.unsolved,
          r.calls || '—',
          r.calls ? fmt(r.duration) : '—',
        ])
      : [],
    'No complete groups in this selection.'
  );
}
function outcomes(rows, acc) {
  const { inputs, reasons } = outcomeCounts(rows);
  const failed = acc.count - acc.passed;
  $('scoreCount').textContent = acc.count + ' scored presses · ' + (rows.length - acc.count) + ' unscored';
  $('failureCount').textContent = failed
    ? failed + ' failures · select a cause to inspect runs'
    : acc.count
      ? 'All scored answers passed.'
      : 'No scored answers in this selection.';
  function bar(row, label, rate, count) {
    el('span', row, label);
    const track = el('span', row, '', 'track');
    el('span', track).style.width = (rate ?? 0) + '%';
    el('strong', row, pct(rate));
    el('span', row, count, 'quantity');
  }
  $('inputBars').replaceChildren();
  for (const { mode, rate, passed, count } of inputs) {
    bar(el('div', $('inputBars'), '', 'outcome'), labels[modes.indexOf(mode)], rate, passed + '/' + count);
  }
  $('reasonBars').replaceChildren();
  for (const [reason, n] of reasons) {
    const row = el('a', $('reasonBars'), '', 'outcome');
    const url = new URL(location.href);
    url.searchParams.set('cause', reason);
    url.searchParams.delete('search');
    url.hash = 'results';
    row.href = url.href;
    bar(row, reason, (100 * n) / failed, n);
  }
}
function render() {
  const rows = archive.filter(included);
  const group = (id) => (groups.get($(id).value) ?? []).filter(included);
  const pairs = $('before').value === $('after').value ? [] : match(group('before'), group('after'));
  const scored = pairs.filter((p) => p.every((r) => typeof r.sample?.passed === 'boolean'));
  const changed = scored.filter(([a, b]) => a.sample.passed !== b.sample.passed);
  const up = changed.filter(([, b]) => b.sample.passed).length;
  const active = recordings.filter((r) => r.available).length;
  $('latest').hidden = !active;
  $('coverage').textContent =
    rows.length +
    ' of ' +
    archive.length +
    ' observations · ' +
    active +
    ' recordings available · Berlin time. Historical runs without video retain metrics only.';
  const totals = $('totals');
  totals.replaceChildren();
  const acc = accuracy(rows);
  outcomes(rows, acc);
  tile(
    totals,
    'Answer accuracy',
    pct(acc.rate),
    acc.passed + ' of ' + acc.count + ' scored observations passed'
  );
  for (const name of [settle, 'First RCA delta', 'Code visible']) {
    const n = rows.filter((r) => r.metrics.has(name)).length;
    tile(
      totals,
      name + ' · p95',
      fmt(quantile(rows, name)),
      n + ' measured · median ' + fmt(quantile(rows, name, 0.5))
    );
  }
  $('matched').textContent =
    pairs.length +
    ' paired submissions. Only unique matches on task, source browser, input, press, target and Reader are compared. ' +
    (pairs.length ? 'Results are descriptive.' : 'Select experiments with overlapping cases.');
  const deltas = $('delta');
  deltas.replaceChildren();
  const sides = [0, 1].map((i) => accuracy(scored.map((pair) => pair[i])));
  tile(
    deltas,
    'Accuracy change',
    diff(sides[0].rate, sides[1].rate, true),
    sides.map((x) => pct(x.rate)).join(' → ')
  );
  tile(deltas, 'Recovered / regressed', up + ' / ' + (changed.length - up), scored.length + ' paired scores');
  for (const name of [settle, 'Code visible']) {
    const [a, b] = measure(pairs, name);
    tile(
      deltas,
      name + ' · Δ p95',
      diff(a.p95, b.p95),
      fmt(a.p95) + ' → ' + fmt(b.p95) + ' · ' + a.n + ' pairs'
    );
  }
  const scores = [];
  for (const [i, m] of modes.entries())
    for (const k of [1, 2]) {
      const f = (r) => r.sample?.mode === m && r.sample.step === k;
      const all = rows.filter(f);
      if (!all.length) continue;
      const [a, b] = [0, 1].map((j) => accuracy(scored.filter(([r]) => f(r)).map((pair) => pair[j])));
      scores.push([
        labels[i] + ' · ' + step({ step: k }),
        share(accuracy(all)),
        share(a),
        share(b),
        diff(a.rate, b.rate, true),
        fmt(quantile(all, settle)),
      ]);
    }
  table(
    'accuracy',
    ['Input', 'All scored', 'Paired baseline', 'Paired candidate', 'Δ accuracy', 'All p95 settled'],
    scores
  );
  const names = [
    ...new Set([
      settle,
      'RCA receipt',
      'First model text',
      'First RCA delta',
      'Reader observed',
      'Code visible',
      'Correct output',
      ...rows.flatMap((r) => [...r.metrics.keys()]).sort(),
    ]),
  ];
  const bars = names
    .map((name) => ({
      name,
      values: rows.map((r) => r.metrics.get(name)).filter(Number.isFinite),
    }))
    .filter((x) => x.values.length);
  const max = Math.max(1, ...bars.map((x) => percentile(x.values)));
  table(
    'latency',
    ['Trace', 'All n', 'All p50', 'All p95', 'Pairs', 'Baseline p95', 'Candidate p95', 'Δ p95'],
    bars.map(({ name, values }) => {
      const [a, b] = measure(pairs, name);
      return [
        name,
        values.length,
        fmt(percentile(values, 0.5)),
        {
          text: fmt(percentile(values)),
          fill: (percentile(values) * 100) / max,
          cls: 'bar',
        },
        a.n,
        fmt(a.p95),
        fmt(b.p95),
        diff(a.p95, b.p95),
      ];
    })
  );
  compareInputs(group('after'));
  table(
    'experiments',
    ['Experiment · revision', 'Last run', 'Runs', 'Accuracy', 'Incomplete', 'First delta p95', 'Settled p95'],
    [...groups].flatMap(([name, items]) => {
      const rs = items.filter(included);
      return rs.length
        ? [
            [
              name,
              when(rs[0]),
              rs.length,
              share(accuracy(rs)),
              rs.filter((r) => score(r).text === 'Incomplete').length,
              fmt(quantile(rs, 'First RCA delta')),
              fmt(quantile(rs, settle)),
            ],
          ]
        : [];
    })
  );
  table(
    'changes',
    ['Task · source · target · device', 'Input', 'Press', 'Baseline', 'Candidate', 'Reason for failure'],
    changed.map(([a, b]) => [
      link(b),
      mode(b.sample),
      step(b.sample),
      score(a),
      score(b),
      why(b.sample.passed ? a : b),
    ]),
    scored.length ? 'No changes among matched scores.' : 'No paired scores.'
  );
  runDetails(rows);
}
for (const value of new Set(archive.map((r) => r.device).filter(Boolean)))
  $('device').add(new Option(value, value));
for (const [name, items] of groups)
  for (const key of ['before', 'after']) $(key).add(new Option(name + ' (' + items.length + ')', name));
const defaults = {
  before: [...groups.keys()].find((k) => k.startsWith('B4 · Python')) ?? [...groups.keys()].at(-1),
  after: [...groups.keys()].find((k) => k.startsWith('Python · verification')) ?? [...groups.keys()][0],
};
for (const [reason] of outcomeCounts(archive).reasons) $('cause').add(new Option(reason, reason));
const fields = [...filters, 'before', 'after', 'cause', 'search'];
function restore() {
  const url = new URL(location.href);
  for (const k of fields) {
    $(k).value = url.searchParams.get(k) ?? defaults[k] ?? '';
    if ($(k).selectedIndex === -1) $(k).value = defaults[k] ?? '';
  }
  render();
}
for (const k of fields)
  $(k).onchange = () => {
    const url = new URL(location.href);
    for (const f of fields)
      if ($(f).value) url.searchParams.set(f, $(f).value);
      else url.searchParams.delete(f);
    history.pushState(null, '', url);
    render();
  };
$('search').oninput = () => runDetails(archive.filter(included));
$('reset').onclick = () => {
  history.pushState(null, '', location.pathname);
  restore();
};
window.addEventListener('popstate', restore);
restore();
