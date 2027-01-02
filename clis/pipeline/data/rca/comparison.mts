const breakdown = ['Still passing', 'Recovered', 'Regressed', 'Still failing'];
const signed = (n) => (n > 0 ? '+' + n : String(n).replace('-', '−'));
const tone = (n) => (n > 0 ? 'good' : n < 0 ? 'bad' : '');
function eligibleBaseline(name) {
  const b = groups.get(selected);
  const a = groups.get(name);
  return a && b && Date.parse(a[0].started)<Date.parse(b[0].started) && pairedScores(a.filter(matchesFilters),b.filter(matchesFilters)).length>0;
}
function compareStrip(baseline, count, a, b) {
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
      if (key === 'after' || n === name || (n !== selected && eligibleBaseline(n)))
        select.add(new Option(experiment(n) + '   ·   ' + revision(n), n));
    select.value = name || '';
    select.onchange = () =>
      visit(
        urlFor(
          view,
          key === 'before'
            ? { before: select.value }
            : { after: select.value, before: null, scope: select.value, benchmark:null, input:null, step:null }
        )
      );
    if (key === 'before') el('span', strip, '→');
  }
  el(
    'span',
    strip,
    a === b && count < a ? count + ' of ' + a + ' submissions matched per revision' : plural(count, 'pair')
  );
}
function summaryBar(parent, counts, tiles = false) {
  const bar = el('div', parent, null, tiles ? 'squares' : 'segments');
  bar.setAttribute('role', 'img');
  bar.setAttribute('aria-label', counts.map((n, i) => n + ' ' + breakdown[i].toLowerCase()).join(', '));
  counts.forEach((n, i) => {
    if (!n) return;
    const blocks = tiles ? n : 1;
    for (let k = 0; k < blocks; k++) {
      const segment = el('span', bar, null, 'outcome-' + i);
      segment.title = breakdown[i] + ': ' + n;
      if (!tiles) segment.style.flexGrow = n;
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
  const ordered = cells.toSorted((a, b) => Math.max(0, b.net) - Math.max(0, a.net));
  for (const { mode, press, before, after, counts, net } of ordered) {
    const row = el(
      'div',
      card,
      null,
      'accuracy-line ' + (net > 0 ? 'gain' : net < 0 && total.net <= 0 ? 'loss' : '')
    );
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
  const gains = cells.filter((c) => c.net > 0);
  const highlight = gains[0];
  const actions = heading(
    title,
    gains.length === 1 && cells.every((c) => c === highlight || c.net === -1)
      ? inputName(highlight.mode) +
          ' ' +
          (highlight.press === 'First' ? 'first submissions' : 'follow-ups') +
          ' gained ' +
          highlight.net +
          (highlight.net === 1 ? ' pass' : ' passes') +
          '. The other groups each lost one.'
      : recovered.length +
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
    el('p', col, breakdown[i]+' · '+pct(100*n/total.before.count));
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
  const equal = cells.every((c) => c.before.count === cells[0].before.count);
  const actions = heading(
    'Where did accuracy change?',
    (equal
      ? 'Each cell compares ' + plural(cells[0].before.count, 'submission') + '.'
      : 'Counts show passes before and after.') + ' Follow-ups can reuse an earlier answer.'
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
        (equal ? '' : plural(c.before.count, 'pair') + '   /   ') +
          c.recovered.length +
          ' recovered   /   ' +
          c.regressed.length +
          ' regressed'
      );
      go(box,pct(c.before.rate)+' → '+pct(c.after.rate)+'  ·  View pairs ›','matrix',{input:m, step:c.press==='First'?1:2});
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
  matrixEvidence(pairs);
}
function traceDetails(pairs, scored, baseline) {
  heading('Paired latency and answer changes', experiment(baseline) + '   →   ' + experiment(selected));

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
  stages.querySelector('p').textContent =
    'Lower is faster   /   ' + plural(values.length, 'stage') + '   /   Measured on both sides';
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
  const ordered=new Map([...groups].map(([key,items])=>[key,items.filter(matchesFilters)]).filter(([,items])=>items.length));
  const baseline = params.get('before') || earlierBaseline(ordered, selected);
  const a = ordered.get(baseline) || [], b = ordered.get(selected) || [];
  const pairs = baseline === selected ? [] : match(a, b),
    scored = baseline === selected ? [] : pairedScores(a, b);
  const details = ['traces', 'answers'].includes(view) && scored.length;
  shell(experiment(selected) + (details ? '   /   Comparison details' : ''), !details);
  if (!['traces', 'answers'].includes(view) || !scored.length)
    compareStrip(baseline, scored.length, a.length, b.length);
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
  if (baseline && groups.has(baseline)) {
    if (scored.length) matchDetails(a,b,pairs,scored);
    go(main, 'Open baseline tests  ›', 'tests', { after: baseline, before: null,benchmark:null }, 'more');
  }
  filterPanel();
}

function regressionView({ regressed, counts, before }) {
  const causes = ['Generation timeout', 'Wrong result or complexity', 'Runtime error'];
  const rank = ([, r]) =>
    (causes.indexOf(failureCause(r.sample)) + 1 || 4) * 10 +
    ['screenshot', 'ax', 'hybrid'].indexOf(r.sample.mode);
  const tasks = [...new Set(regressed.map(([, r]) => r.sample.task))];
  regressed.sort(
    (a, b) =>
      rank(a) - rank(b) ||
      tasks.indexOf(a[1].sample.task) - tasks.indexOf(b[1].sample.task) ||
      a[1].sample.step - b[1].sample.step
  );
  const n = regressed.length;
  const breakdown = outcomeCounts(regressed.map(([, r]) => r)).reasons;
  const reused = regressed.filter(([, r]) => r.sample.step === 2 && /reused/i.test(r.sample.finding)).length;
  heading(
    (n ? plural(n, 'answer') : 'No answers') + ' went from pass to fail',
    reused
      ? breakdown.map(([label, count]) => label + ' ' + count).join(' · ') +
          '. ' +
          plural(reused, 'follow-up') +
          ' reused an earlier answer.'
      : 'Across ' +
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

function matchDetails(a, b, pairs, scored) {
  const panel = el('details', main, null, 'tools pair-settings');
  const exclusions = [a, b].map((rows) => rows.length - pairs.length);
  el('summary', panel, 'Matched sample and model settings');
  el(
    'p',
    panel,
    [
      plural(scored.length, 'scored pair'),
      plural(pairs.length - scored.length, 'ungraded pair'),
      exclusions[0] + ' unmatched baseline',
      exclusions[1] + ' unmatched selected',
    ].join('   /   ')
  );
  if (scored.length < 20)
    el(
      'p',
      panel,
      'Small sample. With fewer than 20 measurements, p95 is the slowest pair value on each side.'
    );
  const columns = [a, b].map((rows) => comparisonSettings(rows));
  compactTable(
    panel,
    ['Recorded settings', 'Baseline', 'Selected'],
    Object.keys(columns[0]).map((label) => [
      label,
      ...columns.map((column) => column[label]),
    ])
  );
}
function evidenceCell(r) {
  const span = document.createElement('span');
  const verdict = score(r);
  if (r.available)
    el('a', span, verdict.text + ' · Replay  ›').href = replayUrl(r);
  else el('span', span, verdict.text + ' · Metrics only', verdict.cls);
  return span;
}
function matrixEvidence(pairs) {
  const mode = params.get('input');
  const press = Number(params.get('step'));
  const selectedPairs = pairs.filter(
    ([r]) => r.sample.mode === mode && r.sample.step === press
  );
  if (!selectedPairs.length) return;
  const panel = section(
    main,
    inputName(mode) + ' · ' + step({ step: press }),
    plural(selectedPairs.length, 'matched pair'),
    'matrix-evidence'
  );
  compactTable(
    panel,
    ['Problem', 'Baseline', 'Selected'],
    selectedPairs.map(([a, b]) => {
      const problem = document.createElement('span');
      el('strong', problem, problemName(b.sample.task));
      el(
        'small',
        problem,
        [
          cap(b.sample.browser),
          deviceName(b.device),
          cap(b.sample.target),
        ].join(' · ')
      );
      return [problem, evidenceCell(a), evidenceCell(b)];
    })
  );
}
