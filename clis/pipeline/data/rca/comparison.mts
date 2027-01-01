const breakdown = ['Still passing', 'Recovered', 'Regressed', 'Still failing'];
const signed = (n) => (n > 0 ? '+' + n : String(n).replace('-', '−'));
const tone = (n) => (n > 0 ? 'good' : n < 0 ? 'bad' : '');
function compareStrip(baseline, count) {
  const strip = el('div', main, null, 'compare-strip');
  for (const [key, title, name] of [
    ['before', 'Baseline', baseline],
    ['after', 'Selected', selected],
  ]) {
    const label = el('label', strip, title);
    const select = el('select', label);
    select.name = key;
    if (!name || !groups.has(name)) select.add(new Option('Choose a benchmark', ''));
    for (const n of benchmarkNames)
      if (key === 'after' || n !== selected)
        select.add(new Option(experiment(n) + '   ·   ' + revision(n), n));
    select.value = name || '';
    select.onchange = () =>
      visit(
        urlFor(
          view,
          key === 'before'
            ? { before: select.value }
            : { after: select.value, before: null, scope: select.value }
        )
      );
    if (key === 'before') el('span', strip, '→');
  }
  el('span', strip, plural(count, 'pair'));
}
function summaryBar(parent, counts, tiles = false) {
  const bar = el('div', parent, null, tiles ? 'squares' : 'segments');
  bar.setAttribute('role', 'img');
  bar.setAttribute('aria-label', counts.map((n, i) => n + ' ' + breakdown[i].toLowerCase()).join(', '));
  counts.forEach((n, i) => {
    if (!n) return;
    const blocks = tiles && counts.reduce((x, y) => x + y, 0) <= 16 ? n : 1;
    for (let k = 0; k < blocks; k++) {
      const segment = el('span', bar, null, 'outcome-' + i);
      segment.title = breakdown[i] + ': ' + n;
      if (blocks === 1) segment.style.flexGrow = n;
    }
  });
}
function timingCard(parent, pairs) {
  const card = section(parent, 'Response time', '95th percentile   ·   Lower is faster', 'timing');
  for (const name of ['Code visible', settle]) {
    const [a, b] = measure(pairs, name);
    const row = el('div', card);
    el('p', row, name + '   ·   ' + plural(a.n, 'pair'));
    if (!a.n) {
      el('span', row, 'No paired measurements');
      continue;
    }
    const d = b.p95 - a.p95;
    el('strong', row, fmt(a.p95) + '  →  ' + fmt(b.p95));
    el('b', row, d ? fmt(Math.abs(d)) + (d < 0 ? ' faster' : ' slower') : 'Unchanged', tone(-d));
  }
}
function accuracyCard(grid, total, cells) {
  const card = section(grid, 'Answer accuracy', null, 'paired');
  const { before, after } = total;
  const delta = after.rate - before.rate;
  const rate = el('div', card, null, 'rates');
  el('strong', rate, pct(before.rate) + '  →  ' + pct(after.rate));
  el('strong', rate, signed(delta.toFixed(1)) + ' pp', tone(delta));
  el(
    'p',
    card,
    before.passed + ' → ' + after.passed + ' passes out of ' + before.count + ' matched submissions.'
  );
  const fields = el('div', card, null, 'accuracy-line columns');
  for (const s of ['Input', 'Submission', 'Passed before → after', 'Net passes']) el('span', fields, s);
  for (const { mode, press, before, after, counts, net } of cells) {
    const row = el('div', card, null, 'accuracy-line ' + (net > 0 ? 'gain' : net < 0 ? 'loss' : ''));
    el('strong', row, inputName(mode));
    el('span', row, press);
    const cell = el('div', row, null, 'pass-count');
    if (!before.count) {
      el('span', cell, 'No matched pairs');
      continue;
    }
    el('span', cell, before.passed + ' → ' + after.passed);
    summaryBar(cell, counts, true);
    el('strong', row, signed(net), tone(net));
  }
  el('p', card, 'Each square is one pair. Green marks recoveries and red marks regressions.', 'legend');
}
function overview(pairs, total, cells) {
  const { net, recovered, regressed, counts } = total;
  const title =
    net === 0
      ? 'The pass count stayed the same'
      : Math.abs(net) +
        (net > 0 ? ' more' : ' fewer') +
        ' answer' +
        (Math.abs(net) === 1 ? '' : 's') +
        ' passed';
  const actions = heading(
    title,
    recovered.length +
      ' recovered and ' +
      regressed.length +
      ' regressed across ' +
      plural(total.before.count, 'matched submission') +
      '.'
  );
  go(
    actions,
    regressed.length ? 'Review ' + plural(regressed.length, 'regression') + '  →' : 'View regressions  →',
    'regressions',
    {},
    'primary'
  );
  go(actions, 'Compare first vs follow-up  →', 'matrix');
  const grid = el('div', main, null, 'comparison-grid');
  accuracyCard(grid, total, cells);
  const changes = section(grid, 'What changed?', null, 'distribution');
  summaryBar(changes, counts);
  const outcomes = el('div', changes, null, 'counts');
  counts.forEach((n, i) => {
    const col = el('div', outcomes);
    el('strong', col, n, i === 1 ? 'good' : i === 2 ? 'bad' : '');
    el('p', col, breakdown[i]);
  });
  timingCard(grid, pairs);
  const foot = el('div', main, null, 'matched-note');
  el('strong', foot, 'How pairs are matched');
  go(foot, 'Paired timing & changed answers  →', 'traces');
  el(
    'p',
    foot,
    'Same task, browser, deployment, Reader, input and press. Only unique matches count. A follow-up can reuse the first answer.'
  );
}
function matrixView(pairs, cells) {
  const actions = heading(
    'Where did accuracy change?',
    'Counts show passes before and after. Follow-ups can reuse an earlier answer.'
  );
  go(actions, 'Show timing and outcomes  →', 'comparison');
  const grid = el('div', main, null, 'panel matrix');
  for (const s of ['Input method', 'First submission', 'Follow-up']) el('strong', grid, s);
  for (const [i, m] of ['screenshot', 'ax', 'hybrid'].entries()) {
    const label = el('div', grid);
    el('h2', label, inputName(m));
    el('p', label, ['Image only', 'Accessibility text only', 'Text and image'][i]);
    for (const c of cells.filter((c) => c.mode === m)) {
      const box = el('div', grid, null, 'matrix-cell ' + (c.net > 0 ? 'gain' : c.net < 0 ? 'loss' : ''));
      if (!c.before.count) {
        el('p', box, 'No matched pairs');
        continue;
      }
      el('strong', box, c.before.passed + ' → ' + c.after.passed + ' passed');
      el('strong', box, signed(c.net), tone(c.net));
      el(
        'p',
        box,
        plural(c.before.count, 'pair') +
          '   /   ' +
          c.recovered.length +
          ' recovered   /   ' +
          c.regressed.length +
          ' regressed'
      );
    }
  }
  const foot = el('div', main, null, 'matrix-foot');
  for (const [i, s] of ['First submissions', 'Follow-ups', 'Overall'].entries()) {
    const { before, after } = summarizePairs(pairs.filter(([r]) => i === 2 || r.sample.step === i + 1));
    const col = el('div', foot);
    el('p', col, s);
    el('h2', col, before.count ? before.passed + ' → ' + after.passed + ' passed' : 'No pairs');
  }
  go(foot, 'View regressions  →', 'regressions', {}, 'primary');
}
function traceDetails(pairs, scored, baseline) {
  const actions = heading(
    'Paired latency and answer changes',
    experiment(baseline) + '   →   ' + experiment(selected)
  );
  go(actions, 'Overview', 'comparison');
  const stages = section(
    main,
    '95th percentile by stage',
    'Lower is faster. Each stage uses pairs measured on both sides.',
    'detail-grid'
  );
  const keys = new Set([
    settle,
    'RCA receipt',
    'First model text',
    'First RCA delta',
    'Reader observed',
    'Code visible',
    'Correct output',
    ...pairs.flatMap(([a, b]) => [...a.metrics.keys(), ...b.metrics.keys()]).sort(),
  ]);
  const values = [];
  for (const name of keys) {
    const [a, b] = measure(pairs, name);
    if (!a.n) continue;
    const d = b.p95 - a.p95;
    const change = document.createElement('span');
    change.className = tone(-d);
    change.textContent = (d > 0 ? '+' : '') + fmt(d);
    values.push([name, a.n, fmt(a.p95), fmt(b.p95), change]);
  }
  compactTable(stages, ['Stage', 'Pairs', 'Baseline', 'Selected', 'Change'], values);
  const changed = scored.filter(([a, b]) => a.sample.passed !== b.sample.passed);
  const list = section(
    main,
    'Changed answers   ·   ' + changed.length,
    'Recovered means fail to pass. Regressed means pass to fail.',
    'detail-grid'
  );
  compactTable(
    list,
    ['Task', 'Browser', 'Target', 'Input', 'Press', 'Result', 'Failure cause', 'Recording'],
    changed.map(([a, b]) => {
      const s = b.sample;
      const result = document.createElement('strong');
      result.textContent = s.passed ? 'Recovered' : 'Regressed';
      result.className = s.passed ? 'good' : 'bad';
      const action = document.createElement('span');
      if (b.available) el('a', action, 'Replay  ›').href = replayUrl(b);
      else action.textContent = 'Metrics only';
      return [
        cap(s.task),
        cap(s.browser),
        cap(s.target),
        inputName(s.mode),
        s.step === 1 ? 'First' : 'Follow-up',
        result,
        failureCause(s.passed ? a.sample : s),
        action,
      ];
    }),
    'No matched answers changed between these benchmarks.'
  );
  if (view === 'answers') list.scrollIntoView();
}
export function comparisonView() {
  const baseline = params.get('before') || earlierBaseline(groups, selected);
  const a = (groups.get(baseline) || []).filter(matchesFilters),
    b = (groups.get(selected) || []).filter(matchesFilters);
  const pairs = baseline === selected ? [] : match(a, b),
    scored = baseline === selected ? [] : pairedScores(a, b);
  shell(experiment(selected), true);
  if (!['traces', 'answers'].includes(view) || !scored.length) compareStrip(baseline, scored.length);
  const total = summarizePairs(scored);
  if (!scored.length) {
    heading(view === 'regressions' ? 'Regressions' : 'Comparison');
    const card = section(
      main,
      baseline ? 'No comparable scored submissions' : 'No earlier benchmark has matching scores',
      'Matching requires the same task, browser, deployment, Reader, input and press.'
    );
    go(card, 'View benchmark tests  →', 'tests', {}, 'primary more');
  } else if (view === 'regressions') regressionView(total);
  else if (view === 'traces' || view === 'answers') traceDetails(pairs, scored, baseline);
  else {
    const cells = ['screenshot', 'ax', 'hybrid'].flatMap((mode) =>
      [1, 2].map((step) => ({
        mode,
        press: step === 1 ? 'First' : 'Follow-up',
        ...summarizePairs(scored.filter(([r]) => r.sample.mode === mode && r.sample.step === step)),
      }))
    );
    if (view === 'matrix') matrixView(scored, cells);
    else overview(pairs, total, cells);
  }
  if (baseline && groups.has(baseline))
    go(main, 'Open baseline tests  ›', 'tests', { after: baseline, before: null }, 'more');
  filterPanel();
}

function regressionView({ regressed, counts, before }) {
  const causes = ['Generation timeout', 'Wrong result or complexity', 'Runtime error'];
  const rank = ([, r]) =>
    (causes.indexOf(failureCause(r.sample)) + 1 || 4) * 10 +
    ['screenshot', 'ax', 'hybrid'].indexOf(r.sample.mode);
  regressed.sort(
    (a, b) =>
      rank(a) - rank(b) ||
      a[1].sample.task.localeCompare(b[1].sample.task) ||
      a[1].sample.step - b[1].sample.step
  );
  const n = regressed.length;
  heading(
    (n ? plural(n, 'answer') : 'No answers') + ' went from pass to fail',
    'Across ' +
      before.count +
      ' matched submissions, ' +
      counts[1] +
      ' recovered and ' +
      counts[3] +
      ' failed in both benchmarks.'
  );
  if (!n) {
    const card = section(
      main,
      'No regressions to inspect',
      'A regression is a previously passing submission that failed in the selected benchmark.',
      'clear'
    );
    go(card, 'View comparison  →', 'comparison', {}, 'primary more');
    return;
  }
  const index = Math.max(0, Math.min(n - 1, parseInt(params.get('row'), 10) || 0));
  const grid = el('div', main, null, 'inspector');
  const panel = el('section', grid, null, 'overflow panel');
  const table = el('table', panel);
  const head = el('tr', el('thead', table));
  for (const h of ['Task', 'Browser', 'Input', 'Submission', 'Failure', '']) el('th', head, h);
  const body = el('tbody', table);
  const press = (s) => (s.step === 1 ? 'First' : 'Follow-up');
  regressed.forEach(([, r], i) => {
    const s = r.sample,
      row = el('tr', body, null, 'clickable');
    const a = go(el('td', row), cap(s.task), 'regressions', { row: i });
    if (i === index) a.setAttribute('aria-current', 'true');
    row.onclick = (e) => {
      if (!e.target.closest('a') && !getSelection().toString()) a.click();
    };
    for (const val of [cap(s.browser), inputName(s.mode), press(s)]) el('td', row, val);
    el(
      'td',
      row,
      ['Timeout', 'Wrong output', 'Runtime error'][causes.indexOf(failureCause(s))] || failureCause(s),
      'bad'
    );
    el('td', row, '›');
  });
  const [a, b] = regressed[index],
    s = b.sample;
  const detail = el('section', grid, null, 'panel evidence');
  el('strong', detail, 'SUBMISSION  ' + (index + 1) + '  /  ' + n, 'good');
  el('h2', detail, cap(s.task) + '  ·  ' + cap(s.browser));
  el('p', detail, [inputName(s.mode), press(s), cap(s.target), b.device].filter(Boolean).join('   /   '));
  const sides = el('div', detail, null, 'sides');
  for (const [label, r] of [
    ['Baseline', a],
    ['Selected', b],
  ]) {
    const side = el('div', sides),
      checks = r.sample.checks;
    el('p', side, label);
    el('h3', side, r.sample.passed ? 'Passed' : 'Failed', r.sample.passed ? 'good' : 'bad');
    el(
      'div',
      side,
      checks?.total ? checks.passed + ' of ' + checks.total + ' checks passed' : 'No checks recorded'
    );
    const ms = r.metrics.get(settle);
    el('p', side, Number.isFinite(ms) ? fmt(ms) + ' to settle' : 'Settlement unavailable');
  }
  const note = el('div', detail, null, 'finding');
  el('strong', note, failureCause(s), 'bad');
  el('div', note, s.finding || why(b));
  if (b.available) el('a', detail, 'Replay selected test  →', 'primary').href = replayUrl(b);
  else
    el(
      'p',
      detail,
      'Metrics only · No recording available. Settlement includes processing after generation.'
    );
  const foot = el('div', main, null, 'reg-foot');
  el('p', foot, 'Select a submission to compare the two results.');
  go(foot, 'Paired timing & changed answers  →', 'traces');
}
