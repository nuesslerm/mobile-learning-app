export function section(parent, title, caption, cls = '') {
  const card = el('section', parent, null, 'panel block ' + cls);
  el('h2', card, title);
  if (caption) el('p', card, caption);
  return card;
}
export function compactTable(parent, headers, rows, empty) {
  if (!rows.length) return el('p', parent, empty || 'No measurements available.', 'empty');
  const box = el('div', parent, null, 'overflow');
  const grid = el('table', box, null, 'compact');
  const head = el('tr', el('thead', grid));
  for (const name of headers) el('th', head, name).scope = 'col';
  const body = el('tbody', grid);
  for (const values of rows) {
    const tr = el('tr', body);
    for (const entry of values) {
      const cell = el('td', tr);
      if (entry instanceof Node) cell.append(entry);
      else cell.textContent = entry ?? '—';
    }
  }
  return grid;
}
const dateOf = (r) => (Number.isFinite(Date.parse(r.started)) ? berlinDay.format(Date.parse(r.started)) : '');
const dates = [...new Set(recordings.map(dateOf).filter(Boolean))].sort().reverse();
const prettyDate = (d) => day.format(Date.parse(d + 'T12:00:00Z'));
export function scopeView() {
  shell('Overall performance');
  heading('Choose a scope', 'Select a date range or a single benchmark to update the results.');
  const grid = el('div', main, null, 'scope-grid');
  const days = section(grid, 'Date range', 'Berlin time   /   Both dates included');
  const choose = (where, label, detail, change) => {
    const a = go(
      where,
      null,
      'outcomes',
      { cause: null, scope: null, from: null, to: null, ...change },
      'choice'
    );
    const info = el('div', a);
    el('strong', info, label);
    el('p', info, detail);
    el('span', a, '›');
    return a;
  };
  choose(days, 'All benchmarks', plural(archive.length, 'submission'), {});
  const options = el('div', days, null, 'overflow day-list');
  for (const date of dates)
    choose(
      options,
      prettyDate(date),
      plural(archive.filter((r) => dateOf(r) === date).length, 'submission'),
      { from: date, to: date }
    );
  if (dates.length > 1) {
    const form = el('form', days, null, 'range');
    const makeDate = (name, label, value) => {
      const input = el('input', el('label', form, label));
      input.type = 'date';
      input.name = name;
      input.min = dates.at(-1);
      input.max = dates[0];
      input.value = params.get(name) || value;
      input.required = true;
      return input;
    };
    const from = makeDate('from', 'From', dates.at(-1)),
      to = makeDate('to', 'Through', dates[0]);
    from.onchange = () => {
      to.min = from.value;
    };
    el('button', form, 'Apply range', 'secondary');
    form.onsubmit = (e) => {
      e.preventDefault();
      if (from.value > to.value) {
        to.min = from.value;
        to.reportValidity();
        return;
      }
      visit(urlFor('outcomes', { scope: null, from: from.value, to: to.value, cause: null }));
    };
  }
  const bench = section(grid, 'Single benchmark', plural(named.length, 'benchmark') + '   /   Newest first');
  const list = el('div', bench, null, 'overflow names');
  for (const name of named) {
    const tests = testsByGroup.get(name);
    const a = choose(list, experiment(name), revision(name) + '   /   ' + plural(tests.length, 'test'), {
      scope: name,
      after: name,
      before: name === params.get('after') ? params.get('before') : null,
    });
    a.lastElementChild.before(el('time', a, timestamp(tests[0], true)));
  }
}
export function scopeRows() {
  const name = params.get('scope'),
    from = params.get('from'),
    to = params.get('to');
  return (name ? groups.get(name) || [] : archive).filter((r) => {
    const d = dateOf(r);
    return (!from || d >= from) && (!to || (d && d <= to)) && matchesFilters(r);
  });
}
const filterKeys = ['mode', 'target', 'press', 'device', 'browser'];
export function filterPanel() {
  const controls = el('details', main, null, 'tools');
  el(
    'summary',
    controls,
    filterKeys.some((k) => params.has(k)) ? 'Filters applied · Edit filters' : 'Filter submissions'
  );
  const form = el('form', controls, null, 'range');
  for (const [i, key] of filterKeys.entries()) {
    const s = el('select', el('label', form, ['Input', 'Target', 'Press', 'Reader', 'Browser'][i]));
    s.name = key;
    s.add(new Option('All', ''));
    const values = archive.map((r) =>
      key === 'device' ? r.device : r.sample?.[key === 'press' ? 'step' : key]
    );
    for (const value of new Set(values.filter(Boolean)))
      s.add(new Option(key === 'mode' ? inputName(value) : value, value));
    s.value = params.get(key) || '';
  }
  el('button', form, 'Apply', 'primary');
  go(form, 'Reset', view, Object.fromEntries(filterKeys.map((k) => [k, null])));
  form.onsubmit = (e) => {
    e.preventDefault();
    visit(urlFor(view, Object.fromEntries(new FormData(form))));
  };
}
export function outcomeView() {
  const name = params.get('scope'),
    from = params.get('from'),
    to = params.get('to'),
    rows = scopeRows(),
    acc = accuracy(rows);
  const scope = name ? experiment(name) : from || to ? 'Date range' : 'All benchmarks';
  const range = [from || dates.at(-1), to || dates[0]]
    .filter(Boolean)
    .map((d) =>
      /^\d{4}-\d{2}-\d{2}$/.test(d) && Number.isFinite(Date.parse(d)) ? prettyDate(d) : 'Unknown date'
    );
  shell(name ? scope : 'Reader benchmarks');
  const caption = [
    acc.passed + ' of ' + acc.count + ' scored submissions passed',
    rows.length - acc.count + ' unscored',
    name ? revision(name) : [...new Set(range)].join(' – '),
  ].join('   /   ');
  const actions = heading('Overall performance', caption);
  const button = go(actions, null, 'scope', {}, 'secondary scope-button');
  el('span', button, name ? 'Benchmark   /   ' + revision(name) : scope);
  el('strong', button, 'Change scope  ›');
  const grid = el('div', main, null, 'outcome-grid');
  const { inputs, reasons } = outcomeCounts(rows);
  const input = section(
    grid,
    'Accuracy by input',
    acc.count ? pct(acc.rate) + ' overall' : 'No scored submissions'
  );
  const failed = acc.count - acc.passed;
  const causes = section(
    grid,
    'Why answers failed',
    failed ? failed + ' failures   ·   Select a cause to inspect submissions' : 'No failed submissions'
  );
  function bar(parent, value) {
    const track = el('div', parent, null, 'meter');
    el('div', track).style.width = (value || 0) + '%';
  }
  for (const i of inputs) {
    const row = el('div', input, null, 'accuracy-row');
    el('strong', row, inputName(i.mode));
    el('b', row, pct(i.rate), 'good');
    el('span', row, i.passed + '/' + i.count);
    bar(row, i.rate);
  }
  for (const [reason, count] of reasons) {
    const row = go(causes, null, 'results', { cause: reason, search: null }, 'reason');
    el('span', row, reason);
    bar(row, (100 * count) / failed);
    el('strong', row, pct((100 * count) / failed));
    el('span', row, count);
    el('b', row, '›');
  }
  const latency = section(grid, 'Response time');
  compactTable(
    latency,
    ['Stage', 'Samples', 'Median', 'p95'],
    [settle, 'First RCA delta', 'Code visible', 'First model text', 'Reader observed', 'Correct output'].map(
      (key) => {
        const values = rows.map((r) => r.metrics.get(key)).filter(Number.isFinite);
        return [key, values.length, fmt(percentile(values, 0.5)), fmt(percentile(values))];
      }
    )
  );
  const seq = sequences(rows);
  const panel = section(
    grid,
    'First submission vs follow-up',
    seq.complete + ' of ' + seq.total + ' groups have both submissions for all three inputs.'
  );
  const fraction = (s) => {
    const label = document.createElement('abbr');
    label.textContent = s.passed + '/' + s.count;
    label.title =
      pct(s.rate) + ' passed · ' + s.passed + ' of ' + s.count + ' scored submissions in complete groups';
    return label;
  };
  compactTable(
    panel,
    ['Input', 'First', 'Follow-up', 'Gained', 'Lost', 'Neither', 'Calls', 'Time'],
    seq.complete
      ? seq.rows.map((r, i) => [
          inputName(modes[i]),
          fraction(r.first),
          fraction(r.last),
          r.recovered,
          r.lost,
          r.unsolved,
          r.calls,
          r.calls ? Math.round(r.duration / 1000) + ' s' : '—',
        ])
      : [],
    'No complete groups. Match task, browser, target and Reader across all six submissions.'
  );
  if (seq.complete) el('p', panel, 'Time sums model calls, including overlapping work.');
  const links = el('div', main, null, 'more actions');
  go(links, 'All submissions', 'results', { cause: null, search: null });
  if (selected) go(links, 'Compare revisions  →', 'comparison', { after: selected });
  stageSummary(rows);
  filterPanel();
}
export function resultsView() {
  const cause = params.get('cause'),
    q = params.get('search') || '',
    rows = scopeRows();
  const failed = rows.filter((r) => failureCause(r.sample));
  const results = rows.filter(
    (r) =>
      (!cause || failureCause(r.sample) === cause) &&
      [r.title, r.id, r.sample?.task, groupName(r)].join(' ').toLowerCase().includes(q.toLowerCase())
  );
  shell(params.get('scope') ? experiment(params.get('scope')) : 'Overall performance');
  const actions = heading(
    cause || 'All submissions',
    cause
      ? results.length +
          ' of ' +
          failed.length +
          ' failed submissions   /   ' +
          pct(failed.length ? (100 * results.length) / failed.length : undefined)
      : plural(results.length, 'submission')
  );
  const search = el('input', actions);
  search.type = 'search';
  search.placeholder = 'Task, benchmark or run ID';
  search.value = q;
  search.setAttribute('aria-label', search.placeholder);
  search.onchange = () => visit(urlFor('results', { search: search.value }));
  go(actions, 'Change scope', 'scope');
  pageTable(
    ['Benchmark', 'Task', 'Browser', 'Input', 'Submission', 'Answer', 'Settled', 'Berlin', 'Recording'],
    results,
    10,
    (r, row) => {
      const s = r.sample;
      go(el('td', row), experiment(groupName(r)), 'tests', {
        after: groupName(r),
        cause: null,
        search: null,
      });
      el('td', row, cap(s?.task || r.title));
      el('td', row, cap(s?.browser));
      el('td', row, inputName(s?.mode));
      el('td', row, s?.step === 1 ? 'First' : step(s));
      resultCells(row, r);
      const info = el('details', row.children[5]);
      el('summary', info, 'Details');
      el('p', info, [r.id, r.device, s?.target, why(r)].filter(Boolean).join(' · '));
    }
  );
  filterPanel();
}

export function matchesFilters(r) {
  return filterKeys.every(
    (key) =>
      !params.get(key) ||
      String(key === 'device' ? r.device : r.sample?.[key === 'press' ? 'step' : key]) === params.get(key)
  );
}

export function revisionView() {
  shell('Reader benchmarks');
  heading('Benchmark results', 'Newest first   /   Times in Berlin   /   Accuracy counts scored submissions');
  pageTable(
    [
      'Benchmark · revision',
      'Last test',
      'Submissions',
      'Accuracy',
      'Incomplete',
      'First delta p95',
      'Settled p95',
    ],
    [...groups]
      .map(([name, items]) => [name, items.filter(matchesFilters)])
      .filter(([, items]) => items.length),
    12,
    ([name, items], row) => {
      go(el('td', row), name, 'tests', {
        after: name,
        before: name === selected ? params.get('before') : null,
      });
      const a = accuracy(items);
      el('td', row, timestamp(items[0], true));
      el('td', row, items.length);
      el('td', row, a.count ? pct(a.rate) + ' · ' + a.passed + '/' + a.count : 'Unscored');
      el('td', row, items.filter((r) => score(r).text === 'Incomplete').length);
      for (const stage of ['First RCA delta', settle])
        el('td', row, fmt(percentile(items.map((r) => r.metrics.get(stage)))));
    }
  );
  filterPanel();
}
function stageSummary(rows) {
  const details = el('details', main, null, 'tools');
  el('summary', details, 'All stage timings in this scope');
  el(
    'p',
    details,
    'Times start at submission. Model and harness stages use the longest call per submission. With fewer than 20 samples, p95 is the slowest sample.'
  );
  const stages = [...new Set(rows.flatMap((r) => [...r.metrics.keys()]))].sort();
  compactTable(
    details,
    ['Stage', 'Samples', 'Median', 'p95'],
    stages.map((stage) => {
      const values = rows.map((r) => r.metrics.get(stage)).filter(Number.isFinite);
      return [stage, values.length, fmt(percentile(values, 0.5)), fmt(percentile(values))];
    })
  );
}
