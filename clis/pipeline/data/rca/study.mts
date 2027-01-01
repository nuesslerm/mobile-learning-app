function studyReason(row) {
  const c = row.card;
  if (c.generated === false) return 'Generation failed';
  if (c.structure === false) return 'Missing sections';
  if (c.interface === false) return 'Wrong interface';
  if (c.algorithm === false) return 'Failed checks';
  if (c.applied === false) return 'Missed requirement';
  if (c.beginner === false) return 'Unclear explanation';
  if (c.correctness === true) return 'Passed checks';
  return 'Unscored';
}

function studyDetails(rows, chosen) {
  const opened = rows.find((r) => r.id === chosen);
  if (!opened) return;
  const panel = el('section', main, null, 'study-detail');
  el('h2', panel, opened.task + ' · ' + studyReason(opened));
  el(
    'p',
    panel,
    [opened.model, opened.effort, opened.pipeline, opened.prompt].join(
      '   /   '
    )
  );
  const links = el('div', panel, null, 'actions');
  if (opened.run && /^run-[a-zA-Z0-9-]+$/.test(opened.run)) {
    const run = recordings.find((r) => r.id === opened.run && r.available);
    if (run) {
      const url = new URL(opened.run + '/rca.html', location.href);
      url.searchParams.set('at', opened.start);
      el('a', links, 'Open synchronized replay →', 'primary').href = url.href;
      url.search = '?trace=1';
      el('a', links, 'Inputs and trace →').href = url.href;
      el('a', links, 'Harness log →').href = opened.run + '/report.html';
    } else el('span', links, 'Recording unavailable');
  } else el('span', links, 'No linked recording');
  if (
    opened.receipt &&
    /^[a-f0-9-]{36}$/.test(opened.receipt) &&
    ['127.0.0.1', 'localhost', '[::1]'].includes(location.hostname)
  ) {
    const details = el('details', panel);
    el('summary', details, 'Inspect private request and response');
    const body = el('pre', details);
    details.ontoggle = async () => {
      body.textContent = '';
      if (!details.open) return;
      try {
        const response = await fetch('/requests/' + opened.receipt + '.json', {
          cache: 'no-store',
          redirect: 'error',
        });
        if (!response.ok) throw Error();
        const value = await response.json();
        if (details.open)
          body.textContent = JSON.stringify(
            value,
            (k, v) =>
              typeof v === 'string' && v.length > 50000 ? '[attachment]' : v,
            2
          );
      } catch {
        body.textContent = 'Private request unavailable on this host.';
      }
    };
  }
  el(
    'p',
    panel,
    'Invocation  ' +
      opened.id +
      '   /   ' +
      (opened.receipt || 'No receipt') +
      '   /   ' +
      (opened.reused ? 'Reused' : 'Observed')
  );
}

export async function studyView() {
  shell('Reader benchmarks');
  heading(
    'Model experiments',
    'Fresh calls only   /   Unknown scores stay unscored   /   CLI durations exclude Reader rendering'
  );
  const current = main;
  let rows;
  try {
    const response = await fetch('experiments.json', {
      cache: 'no-store',
      redirect: 'error',
    });
    if (!response.ok) throw Error();
    rows = (await response.json()).rows;
    if (!Array.isArray(rows) || !rows.length) throw Error();
  } catch {
    el(
      'p',
      current,
      'No experiment report. Run wf rca experiment dashboard for this catalog.',
      'empty'
    );
    return;
  }
  if (current !== main) return;
  const groups = new Map();
  for (const row of rows) {
    if (row.reused) continue;
    const key = [
      row.model,
      row.effort,
      row.pipeline,
      row.prompt,
      row.variant,
      step(row.card),
    ].join(' · ');
    if (!groups.has(key)) groups.set(key, []);
    groups.get(key).push(row);
  }
  const names = [...groups.keys()];
  const chosen = (key, fallback) =>
    groups.has(params.get(key)) ? params.get(key) : fallback;
  const before = chosen('baseline', names[0]);
  const selectedGroup = names.find((name) =>
    groups.get(name).some((r) => r.id === params.get('call'))
  );
  const after = chosen('candidate', selectedGroup || names[1] || names[0]);
  const strip = el('div', main, null, 'compare-strip study');
  for (const [key, label, value] of [
    ['baseline', 'Baseline', before],
    ['candidate', 'Candidate', after],
  ]) {
    const wrapper = el('label', strip, label);
    const select = el('select', wrapper);
    select.id = 'study-' + key;
    for (const name of names) {
      const option = el('option', select, name);
      option.selected = name === value;
    }
    select.onchange = () =>
      visit(urlFor('experiments', { [key]: select.value, call: null }));
  }
  const left = groups.get(before),
    right = groups.get(after);
  const pairs = right.flatMap((b) => {
    const a = left.filter((x) => x.match && x.match === b.match);
    return a.length === 1 &&
      right.filter((x) => x.match === b.match).length === 1
      ? [[a[0], b]]
      : [];
  });
  const matched = new Map(pairs.map(([a, b]) => [b.id, a]));
  const summary = el('div', main, null, 'study-grid');
  for (const [label, all, col] of [
    ['Baseline', left, 0],
    ['Candidate', right, 1],
  ]) {
    const sample = pairs.map((p) => p[col]);
    const box = el('section', summary, null, 'panel');
    const count = sample.filter((r) => r.card.correctness === true).length;
    const unknown = sample.filter((r) => r.card.correctness == null).length;
    el(
      'h2',
      box,
      label + '   ·   ' + count + ' / ' + sample.length + ' passed'
    );
    const bar = el('div', box, null, 'study-bar');
    el('div', bar).style.width = (100 * count) / (sample.length || 1) + '%';
    el(
      'p',
      box,
      unknown + ' unknown   /   ' + (all.length - sample.length) + ' unmatched'
    );
    const times = sample
      .map((r) => r.card.completionMs)
      .filter(Number.isFinite);
    const tokens = sample.map((r) => r.tokens).filter(Number.isFinite);
    el(
      'p',
      box,
      'Median ' +
        fmt(percentile(times, 0.5)) +
        '   /   p95 ' +
        fmt(percentile(times)) +
        '   /   n = ' +
        times.length
    );
    el(
      'p',
      box,
      tokens.length
        ? tokens.reduce((a, b) => a + b, 0).toLocaleString() +
            ' tokens across ' +
            tokens.length +
            ' calls'
        : 'Token usage unavailable'
    );
  }
  const picked = rows.find((r) => r.id === params.get('call'));
  if (picked) studyDetails(rows, picked.id);
  el('h2', main, 'Candidate cases');
  el(
    'p',
    main,
    'Matched by original input, step and repetition. Small samples are exploratory.'
  );
  pageTable(
    [
      'Case',
      'Baseline',
      'Candidate',
      'First text',
      'Completion',
      'Change',
      'Evidence',
    ],
    right,
    10,
    (r, tr) => {
      const a = matched.get(r.id);
      el('td', tr, r.task, 'bold');
      el('td', tr, a ? studyReason(a) : 'Unmatched');
      el('td', tr, studyReason(r), r.card.correctness === false ? 'bad' : '');
      el('td', tr, fmt(r.first));
      el('td', tr, fmt(r.card.completionMs));
      const regressed =
        a?.card.correctness === true && r.card.correctness === false;
      el(
        'td',
        tr,
        regressed
          ? 'Regressed'
          : a?.card.correctness === false && r.card.correctness === true
            ? 'Recovered'
            : '—',
        regressed ? 'bad' : ''
      );
      go(el('td', tr), 'Inspect →', 'experiments', { call: r.id });
    }
  );
  if (history.state?.y) scrollTo(0, history.state.y);
}
