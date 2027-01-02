function studyReason(row) {
  const c = row.card;
  if (c.generated === false) return 'Generation failed';
  if (c.structure === false)
    return 'Invalid or missing ' + (row.missing?.join(', ') || 'sections');
  if (c.retained === false) return 'Lost earlier constraint';
  if (c.requirements === false) return 'Design requirement missed';
  if (c.interface === false) return 'Wrong interface';
  if (c.algorithm === false) return 'Failed checks';
  if (c.applied === false) return 'Missed requirement';
  if (c.beginner === false) return 'Unclear explanation';
  if (c.correctness === true) return 'Passed checks';
  return 'Unscored';
}

const studyModel = (r) =>
  ({
    'claude-sonnet-5-5': 'Sonnet 5.5',
    'gpt-6.2-sol': 'Sol 6.2',
    'gpt-6.3-astra': 'Astra 6.3',
  })[r.model] || r.model;
const studyTask = (r) =>
  ({
    water: 'Trapping rain water',
    oranges: 'Rotting oranges',
    workers: 'Shared workers',
    flight: 'Flight discount',
  })[r.task] || r.task;
const studyPrompt = (r) => r.prompt.split(' · ')[0].replace('answer@', '');
const studyTime = (r) =>
  timestamp(
    { started: new Date(Number(r.startedNs) / 1e6).toISOString() },
    true
  );
const studyLabel = (r) =>
  [studyModel(r), r.effort, studyPrompt(r), r.fast ? 'Fast' : null]
    .filter(Boolean)
    .join(' · ');
const studySide = (rows, index) => rows.map((pair) => pair[index]);
const studyTimes = (rows) =>
  rows.map((r) => r.card.completionMs).filter(Number.isFinite);

export function studyPairs(left, right) {
  const unique = (rows) => {
    const byMatch = new Map();
    for (const r of rows)
      if (r.match) byMatch.set(r.match, byMatch.has(r.match) ? null : r);
    return byMatch;
  };
  const a = unique(left),
    b = unique(right);
  return right.flatMap((r) =>
    a.get(r.match) && b.get(r.match) ? [[a.get(r.match), r]] : []
  );
}

export function pairedResult(pairs, field) {
  const score = (r) =>
    ['diagram', 'glanceable'].includes(field)
      ? r.reviews?.[0]?.[field]
      : r.card[field];
  const measured = pairs.filter((pair) =>
    pair.every((r) => typeof score(r) === 'boolean')
  );
  const counts = [0, 1].map(
    (i) => measured.filter((pair) => score(pair[i])).length
  );
  return { counts, n: measured.length };
}

function effortChange(a, b, finalists) {
  if (a.promptHash !== b.promptHash) return null;
  if (
    a.model < b.model &&
    finalists.has(a.candidate) &&
    finalists.has(b.candidate)
  )
    return [
      'Finalists',
      a.card.step === 2 ? 'Follow-up answers' : 'First answers',
      studyLabel(a) + ' → ' + studyLabel(b),
    ];
  if (a.model === b.model && a.effort === 'low' && b.effort !== 'low')
    return [
      'Effort',
      'Raise reasoning to ' + b.effort,
      studyModel(b) + ' with the same prompt and input mode.',
    ];
  return null;
}

function studyChange(a, b, finalists) {
  if (a.phase === 'exploration') return effortChange(a, b, finalists);
  if (a.model !== b.model || a.effort !== b.effort) return null;
  if (!a.fast && b.fast && a.promptHash === b.promptHash)
    return [
      'Speed',
      'Enable Fast mode',
      'Same prompt and reasoning effort. Only the requested speed tier changes.',
    ];
  if (!!a.fast !== !!b.fast || studyPrompt(a) === studyPrompt(b)) return null;
  if (studyPrompt(a) !== '1.0.0') return null;
  if (studyPrompt(b) === '1.1.0')
    return [
      'Prompt',
      'Teach with smaller examples',
      'Explain why one step works. Trace a single choice or show each minute of a timeline.',
    ];
  if (studyPrompt(b) === '1.0.1')
    return [
      'Prompt',
      'Keep the Python entry point',
      'Require the exact class and method signature expected by the coding judge.',
    ];
  return null;
}

export function studyChanges(groups) {
  const changes = [];
  const finalists = new Set(
    [...groups.values()]
      .filter(([r]) => r.phase === 'exploration' && r.card.step === 2)
      .map(([r]) => r.candidate)
  );
  for (const [baseline, left] of groups) {
    const a = left[0];
    if (!a.phase) continue;
    for (const [candidate, right] of groups) {
      const b = right[0];
      if (
        a.phase !== b.phase ||
        a.proposal !== b.proposal ||
        a.variant !== b.variant ||
        a.pipeline !== b.pipeline ||
        a.card.step !== b.card.step
      )
        continue;
      const change = studyChange(a, b, finalists);
      if (!change) continue;
      const pairs = studyPairs(left, right);
      if (pairs.length)
        changes.push({
          baseline,
          candidate,
          change,
          pairs,
          started: Math.max(...pairs.flat().map((r) => Number(r.startedNs))),
        });
    }
  }
  return changes.sort((a, b) => b.started - a.started);
}

function changeMetric(parent, label, before, after, style = '') {
  const line = el('div', parent, null, 'change-metric');
  el('span', line, label);
  el('strong', line, before);
  el('span', line, '→');
  el('strong', line, after, style);
}

function changeSetting(kind, r) {
  if (kind === 'Effort') return cap(r.effort);
  if (kind === 'Prompt') return 'v' + studyPrompt(r);
  if (kind === 'Speed') return r.fast ? 'Fast' : 'Standard';
  return studyModel(r);
}

function changeCard(parent, entry) {
  const {
    baseline,
    candidate,
    pairs,
    change: [kind, title, reason],
  } = entry;
  const [a, b] = pairs[0];
  const link = go(
    parent,
    '',
    'experiments',
    { baseline, candidate, call: null },
    'panel change-card'
  );
  const top = el('div', link, null, 'change-top');
  el(
    'span',
    top,
    kind +
      ' · ' +
      (kind === 'Finalists' ? step(b.card) : studyModel(b) + ' ' + b.effort)
  );
  el('span', top, plural(pairs.length, 'pair'));
  el('h2', link, title);
  el('p', link, reason);
  const label = (r) => changeSetting(kind, r);
  changeMetric(link, 'Setting', label(a), label(b));
  const times = pairs.filter((pair) =>
    pair.every((r) => Number.isFinite(r.card.completionMs))
  );
  const [l, r] = [0, 1].map((i) =>
    studyMedian(studyTimes(studySide(times, i)))
  );
  changeMetric(
    link,
    'Median',
    fmt(l),
    fmt(r),
    l > r ? 'good' : l < r ? 'bad' : ''
  );
  pairedScore(link, pairs, 'correctness', 'Code');
  pairedScore(link, pairs, 'beginner', 'Explanation');
  const foot = el('div', link, null, 'change-foot');
  el('span', foot, studyTime({ startedNs: entry.started }) + ' Berlin');
  el('strong', foot, 'Compare →');
}

function failureLinks(parent, rows) {
  const links = el('div', parent, null, 'failure-links');
  for (const [study, name, metric] of [
    ['explanation', 'Explanation', 'beginner'],
    ['code', 'Code', 'correctness'],
  ]) {
    const count = rows.filter(
      (r) => r.phase && !r.reused && r.card[metric] === false
    ).length;
    if (count)
      go(
        links,
        name + ' failures (' + count + ')',
        'experiments',
        { study, call: null, baseline: null, candidate: null },
        'secondary'
      );
  }
}

function failureView(rows, study, changes) {
  const metric = study === 'code' ? 'correctness' : 'beginner';
  const measured = rows.filter((r) => r.phase && !r.reused);
  const judged = measured.filter((r) => typeof r.card[metric] === 'boolean');
  const failed = judged
    .filter((r) => r.card[metric] === false)
    .sort((a, b) => Number(b.startedNs) - Number(a.startedNs));
  const unknown = measured.length - judged.length;
  const actions = heading(
    cap(study) + ' failures',
    failed.length +
      ' failed out of ' +
      judged.length +
      ' scored' +
      (unknown ? ' · ' + unknown + ' not reviewed' : '') +
      ' · All experiments'
  );
  go(actions, 'Experiment history', 'experiments', { study: null, call: null });
  const list = el('div', main, null, 'study-grid change-grid');
  for (const row of failed) {
    const pair = changes.find((c) => c.pairs.some((p) => p.includes(row)));
    const link = go(
      list,
      '',
      'experiments',
      { call: row.id, baseline: pair?.baseline, candidate: pair?.candidate },
      'panel change-card'
    );
    el('span', link, studyLabel(row), 'change-top');
    el('h2', link, studyTask(row) + ' · ' + step(row.card));
    const reason =
      metric === 'correctness'
        ? studyCodeReason(row)
        : row.reviews?.[0]?.reason || row.review;
    el('p', link, reason || 'Reviewer comment unavailable.');
    const foot = el('div', link, null, 'change-foot');
    el('span', foot, studyTime(row) + ' Berlin');
    el('strong', foot, 'Inspect →');
  }
  if (history.state?.y) scrollTo(0, history.state.y);
}

function studyIndex(groups, changes) {
  const actions = heading(
    'Experiment history',
    'Newest first · Scores show passes out of matched cases. A dash means no paired score.'
  );
  go(
    actions,
    'Compare any settings',
    'experiments',
    { study: 'custom', call: null },
    'secondary'
  );
  failureLinks(main, [...groups.values()].flat());
  const grid = el('div', main, null, 'study-grid change-grid');
  for (const item of changes) changeCard(grid, item);
  studyOverview(groups);
  formatStudyTables();
}

function studyTrail() {
  const back = dashboard.querySelector('.back');
  back.closest('.topbar').classList.add('study-nav');
  if (
    !history.state?.inside &&
    (params.has('candidate') ||
      params.has('call') ||
      ['code', 'explanation', 'screen', 'custom'].includes(params.get('study')))
  ) {
    back.href = urlFor(
      'experiments',
      params.has('call')
        ? ['code', 'explanation'].includes(params.get('study'))
          ? { call: null, candidate: null, baseline: null }
          : { call: null }
        : { candidate: null, baseline: null, study: null }
    );
  }
}

function comparisonHeader(change, left, right) {
  const actions = heading(
    change?.[1] || 'Compare settings',
    change?.[2] ||
      'Matched by input, step and repetition. CLI times exclude Reader rendering.'
  );
  go(actions, 'Experiment history', 'experiments', {
    study: null,
    call: null,
    baseline: null,
    candidate: null,
  });
  if (change?.[0] === 'Prompt' && right.instruction) {
    const prompt = el('details', main, null, 'instruction panel');
    el(
      'summary',
      prompt,
      'Added instructions · ' + studyPrompt(left) + ' → ' + studyPrompt(right)
    );
    el('p', prompt, right.instruction);
  }
}
export function studyCodeReason(row) {
  const c = row.card;
  if (c.generated === false)
    return 'Generation failed or the requested model could not be verified.';
  if (c.structure === false)
    return (
      'Invalid or missing sections: ' +
      (row.missing?.join(', ') || 'required answer structure') +
      '.'
    );
  if (
    row.task === 'workers' &&
    (c.retained === false || c.requirements === false)
  ) {
    const labels = [
      'module',
      'imports',
      'name',
      'class',
      'classic',
      'same origin',
      'credentials',
      'options',
      'legacy overload',
    ];
    const missing = (row.checks || []).flatMap((v, i) =>
      v !== true ? [labels[i]] : []
    );
    return (
      'The checker could not confirm ' +
      (missing.join(', ') || 'the original requirements') +
      '.'
    );
  }
  if (c.interface === false && ['water', 'oranges'].includes(row.task))
    return (
      'The judge requires Solution.' +
      (row.task === 'water' ? 'trap' : 'orangesRotting') +
      '(). The submitted interface did not match.'
    );
  if (c.algorithm === false) return 'The program failed the input checks.';
  if (c.correctness === true)
    return row.task === 'workers'
      ? 'The design met the checked requirements.'
      : 'The program passed the required checks.';
  if (c.correctness === false) return studyReason(row) + '.';
  return 'No code verdict was recorded.';
}

function studyVerdict(value) {
  return value === true
    ? 'Passed'
    : value === false
      ? 'Failed'
      : 'Not reviewed';
}

function reviewBlock(parent, name, val) {
  const box = el('section', parent, null, 'answer-block panel');
  const top = el('div', box, null, 'change-top');
  el('h2', top, name);
  el(
    'strong',
    top,
    studyVerdict(val),
    val === true ? 'good' : val === false ? 'bad' : ''
  );
  return box;
}

function readerExplanation(parent, row) {
  const box = reviewBlock(parent, 'Explanation', row.card.beginner);
  const parts = row.answer?.explanation;
  const preview = parts?.Answer?.split('$$')[0].trim();
  if (preview) el('p', box, preview, 'answer-copy');
  if (!parts) el('p', box, 'Explanation text unavailable for this recording.');
  const more = Object.entries(parts || {}).filter(
    ([key, text]) => key !== 'Answer' || text !== preview
  );
  if (more.length) {
    const full = el('details', box);
    el('summary', full, 'Full explanation and example');
    for (const [key, text] of more) {
      el('h3', full, key);
      el('p', full, text, 'answer-copy');
    }
  }
  for (const judge of row.reviews || []) {
    const verdict = el('div', box, null, 'answer-verdict');
    el(
      'strong',
      verdict,
      'Vision review · ' + studyModel({ model: judge.identity })
    );
    el('p', verdict, judge.reason || 'No reviewer comment recorded.');
    for (const [name, value] of [
      ['Visual example', judge.diagram],
      ['Readable at a glance', judge.glanceable],
    ]) {
      const line = el('div', verdict, null, 'change-top');
      el('span', line, name);
      el('strong', line, studyVerdict(value), value ? 'good' : 'bad');
    }
  }
  if (!row.reviews?.length)
    el(
      'p',
      box,
      row.review ||
        (row.card.beginner == null
          ? 'No independent visual review was run.'
          : 'Reviewer comment unavailable.'),
      'answer-verdict'
    );
}

function readerCode(parent, row) {
  const box = reviewBlock(parent, 'Code', row.card.correctness);
  const checks = row.checks || [];
  if (row.answer?.code) el('pre', box, row.answer.code, 'answer-source');
  else el('p', box, 'Submitted code unavailable.');
  const verdict = el('div', box, null, 'answer-verdict');
  if (checks.length)
    el(
      'strong',
      verdict,
      checks.filter((v) => v === true).length +
        ' / ' +
        checks.length +
        (row.task === 'workers'
          ? ' requirements confirmed'
          : ' test cases passed')
    );
  el('p', verdict, studyCodeReason(row));
  const failed = checks.flatMap((v, i) => (v === false ? [i + 1] : []));
  if (failed.length)
    el('p', verdict, 'Failed test numbers: ' + failed.join(', '));
}

function readerMedia(panel, row) {
  if (!/^[a-f0-9-]{36}$/.test(row.receipt)) return;
  if (row.clip) {
    const video = el('video', panel, null, 'reader-clip');
    video.controls = true;
    video.playsInline = true;
    video.preload = 'metadata';
    video.setAttribute('aria-label', studyTask(row) + ' Reader replay');
    if (row.frames) video.poster = 'clips/' + row.receipt + '-compact.png';
    video.onerror = () =>
      video.replaceWith(document.createTextNode('Recording unavailable.'));
    video.src = 'clips/' + row.receipt + '.mp4';
  }
  if (row.frames) {
    const frames = el('details', panel, null, 'judge-frames');
    el('summary', frames, 'Screens reviewed by the judge');
    for (const mode of ['compact', 'expanded']) {
      const src = 'clips/' + row.receipt + '-' + mode + '.png';
      const link = el('a', frames, cap(mode) + ' view ↗');
      link.href = src;
      const image = el('img', link);
      image.loading = 'lazy';
      image.alt = cap(mode) + ' Reader image used in the review';
      image.src = src;
    }
  }
}

function studyDetails(opened, pairs) {
  const pair = pairs.find((p) => p.includes(opened));
  const actions = heading(
    studyTask(opened),
    studyLabel(opened) +
      ' · ' +
      step(opened.card) +
      ' · Repeat ' +
      (opened.rep ?? '—')
  );
  if (pair)
    pair.forEach((row, i) => {
      const link = go(
        actions,
        i ? 'After' : 'Before',
        'experiments',
        { call: row.id },
        row === opened ? 'primary' : 'secondary'
      );
      if (row === opened) link.setAttribute('aria-current', 'page');
    });
  const panel = el('section', main, null, 'study-detail');
  readerMedia(panel, opened);
  const answers = el('div', panel, null, 'answer-grid');
  readerExplanation(answers, opened);
  readerCode(answers, opened);
  const meta = el('details', panel, null, 'run-meta panel');
  el('summary', meta, 'Timing and request details');
  studyMetadata(meta, opened);
  if (history.state?.y) scrollTo(0, history.state.y);
}

function studyMetadata(panel, opened) {
  if (opened.phase) {
    el(
      'p',
      panel,
      timestamp(
        { started: new Date(Number(opened.startedNs) / 1e6).toISOString() },
        true
      ) +
        ' Berlin   /   ' +
        opened.phase +
        '   /   Repeat ' +
        opened.rep +
        '   /   ' +
        (opened.tokens?.toLocaleString() ?? 'Unknown') +
        ' tokens'
    );
    el(
      'p',
      panel,
      'First text ' +
        fmt(opened.first) +
        '   /   Python parsed ' +
        fmt(opened.codeAvailableMs) +
        '   /   CLI complete ' +
        fmt(opened.card.completionMs)
    );
    el(
      'p',
      panel,
      'Input ' +
        opened.inputHash +
        '   /   Revision ' +
        opened.revision.slice(0, 9)
    );
  }

  const links = el('div', panel, null, 'actions');
  if (opened.clip && /^[a-f0-9-]{36}$/.test(opened.receipt)) {
    el('a', links, 'Watch Reader replay →', 'primary').href =
      'clips/' + opened.receipt + '.mp4';
  } else if (opened.run && /^run-[a-zA-Z0-9-]+$/.test(opened.run)) {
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
  main.classList.add('model-study');
  studyTrail();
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
      row.phase,
    ]
      .filter(Boolean)
      .join(' · ');
    if (!groups.has(key)) groups.set(key, []);
    groups.get(key).push(row);
  }
  const changes = studyChanges(groups);
  const mode = params.get('study');
  if (!params.has('call') && ['code', 'explanation'].includes(mode))
    return failureView(rows, mode, changes);
  return studyRoute(rows, groups, changes);
}

function studyRoute(rows, groups, changes) {
  const names = [...groups.keys()];
  const chosen = (key, fallback) =>
    groups.has(params.get(key)) ? params.get(key) : fallback;
  const before = chosen('baseline', names[0]);
  const selectedGroup = names.find((name) =>
    groups.get(name).some((r) => r.id === params.get('call'))
  );
  const after = chosen('candidate', selectedGroup || names[1] || names[0]);
  const selected = changes.find(
    (x) => x.baseline === before && x.candidate === after
  );
  const manual = ['screen', 'custom'].includes(params.get('study'));
  if (
    !manual &&
    !['call', 'baseline', 'candidate'].some((key) => params.has(key)) &&
    changes.length
  )
    return studyIndex(groups, changes);
  const left = groups.get(before),
    right = groups.get(after);
  const pairs = studyPairs(left, right);
  if (params.has('call')) {
    const picked = rows.find((r) => r.id === params.get('call'));
    if (picked) return studyDetails(picked, pairs);
    heading(
      'Answer unavailable',
      'This invocation is missing from this report.'
    );
    return;
  }
  comparisonHeader(selected?.change, left[0], right[0]);
  studySelectors(names, before, after, !!selected);
  studyComparison(groups, left, right, pairs, before, after);
}

function studySelectors(names, before, after, folded) {
  const panel = folded ? el('details', main, null, 'study-options') : main;
  if (folded) el('summary', panel, 'Change settings');
  const strip = el('div', panel, null, 'compare-strip study');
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
}

function pairedScore(parent, pairs, field, label) {
  const { counts, n } = pairedResult(pairs, field);
  const score = (i) => (n ? counts[i] + ' / ' + n : '—');
  changeMetric(
    parent,
    label,
    score(0),
    score(1),
    n && counts[1] < n ? 'bad' : n ? 'good' : ''
  );
}

function studySummary(left, right, pairs) {
  const box = el(
    'div',
    el('div', main, null, 'study-grid'),
    null,
    'panel paired'
  );
  const unmatched = left.length + right.length - 2 * pairs.length;
  const stats = el('div', box, null, 'change-top');
  el('strong', stats, plural(pairs.length, 'matched pair'));
  if (unmatched) el('span', stats, unmatched + ' unmatched');
  const short = (row) =>
    row.phase
      ? studyLabel(row)
      : [row.model, row.effort, row.variant].join(' · ');
  changeMetric(box, 'Settings', 'Before', 'After');
  changeMetric(box, '', short(left[0]), short(right[0]));
  if (!pairs.length) {
    el(
      'p',
      box,
      'No matched cases. Choose settings with the same input, step and repetition.'
    );
    return;
  }
  pairedScore(box, pairs, 'correctness', 'Code passed');
  pairedScore(box, pairs, 'beginner', 'Explanation passed');
  pairedScore(box, pairs, 'diagram', 'Visual example');
  pairedScore(box, pairs, 'glanceable', 'At a glance');
  const timed = pairs.filter((pair) =>
    pair.every((r) => Number.isFinite(r.card.completionMs))
  );
  const samples = [0, 1].map((i) => studyTimes(studySide(timed, i)));
  changeMetric(
    box,
    'Median',
    ...samples.map((times) => fmt(studyMedian(times)))
  );
  const extra = el('details', box);
  el('summary', extra, 'Timing and token details');
  changeMetric(extra, 'p95', ...samples.map((times) => fmt(percentile(times))));
  changeMetric(extra, 'Timed pairs', ...samples.map((times) => times.length));
  const metered = pairs.filter((pair) =>
    pair.every((r) => Number.isFinite(r.tokens))
  );
  changeMetric(
    extra,
    'Tokens',
    ...[0, 1].map((i) =>
      metered.length
        ? studySide(metered, i)
            .reduce((sum, r) => sum + r.tokens, 0)
            .toLocaleString()
        : '—'
    )
  );
  el(
    'p',
    extra,
    plural(metered.length, 'pair') +
      ' with usage data. Times exclude Reader rendering.'
  );
  el(
    'p',
    box,
    'Counts show passes out of paired scores. A dash means no paired score. The full explanation review also checks reasoning and code readability.'
  );
}

function studyComparison(groups, left, right, pairs, before, after) {
  const matched = new Map(pairs.map(([a, b]) => [b.id, a]));
  studySummary(left, right, pairs);
  el('h2', main, 'Review answers');
  el(
    'p',
    main,
    'Open either answer to see the code, explanation and review. Timings exclude Reader rendering.'
  );
  pageTable(['Case', 'Before', 'After', 'Review'], right, 10, (r, tr) => {
    const a = matched.get(r.id);
    el('td', tr, studyTask(r) + (r.rep ? ' · Repeat ' + r.rep : ''), 'bold');
    for (const row of [a, r]) {
      const cell = el('td', tr);
      if (!row) {
        cell.textContent = 'Unmatched';
        continue;
      }
      const outcome = el('div', cell, null, 'case-score');
      el('strong', outcome, fmt(row.card.completionMs));
      for (const [name, value] of [
        ['Code', row.card.correctness],
        ['Explanation', row.card.beginner],
      ])
        el(
          'span',
          outcome,
          name + ' · ' + studyVerdict(value),
          value === false ? 'bad' : ''
        );
    }
    const links = el('div', el('td', tr), null, 'case-links');
    if (a)
      go(links, 'Before', 'experiments', {
        call: a.id,
        baseline: before,
        candidate: after,
      });
    go(links, 'After →', 'experiments', {
      call: r.id,
      baseline: before,
      candidate: after,
    });
  });
  if (!params.has('candidate') || params.get('study') === 'custom')
    studyOverview(groups);
  formatStudyTables();
}

function formatStudyTables() {
  for (const table of main.querySelectorAll('table')) {
    const headers = Array.from(
      table.querySelectorAll('th'),
      (th) => th.textContent
    );
    for (const cell of table.querySelectorAll('td')) {
      cell.dataset.label = headers[cell.cellIndex];
    }
  }
  if (history.state?.y) scrollTo(0, history.state.y);
}

function studyReviews(rows) {
  const judged = rows.filter((r) => typeof r.card.beginner === 'boolean');
  if (!judged.length) return 'Unreviewed';
  return (
    judged.filter((r) => r.card.beginner).length +
    ' / ' +
    judged.length +
    ' passed' +
    (judged.length < rows.length
      ? ' · ' + (rows.length - judged.length) + ' unreviewed'
      : '')
  );
}

function studyOverview(groups) {
  const measured = [...groups].filter(([, all]) => all.some((r) => r.phase));
  if (!measured.length) return;
  const panel = section(
    main,
    'All measured settings',
    'Every scored submission   /   Sorted by code pass rate, then completion time   /   Compare only matching inputs above'
  );
  const changes = studyChanges(groups);
  const summary = measured.map(([key, all]) => {
    const times = all.map((r) => r.card.completionMs).filter(Number.isFinite);
    const count = all.filter((r) => r.card.correctness === true).length;
    const tokens = all.map((r) => r.tokens).filter(Number.isFinite);
    const link = document.createElement('a');
    const r = all[0];
    link.title = key;
    link.textContent = [
      r.model,
      r.effort,
      step(r.card),
      r.phase === 'exploration' ? null : r.prompt.split(' · ')[0],
      r.fast ? 'Fast' : null,
    ]
      .filter(Boolean)
      .join(' · ');
    const paired =
      changes.find((c) => c.candidate === key) ||
      changes.find((c) => c.baseline === key);
    link.href = urlFor('experiments', {
      baseline: paired?.baseline,
      candidate: paired?.candidate || key,
      call: null,
    });
    return {
      pass: count / all.length,
      latency: studyMedian(times) ?? Infinity,
      cells: [
        link,
        new Set(all.map((r) => r.task)).size,
        count + ' / ' + all.length,
        studyReviews(all),
        all.filter((r) => r.card.correctness == null).length,
        fmt(studyMedian(times)),
        fmt(percentile(times)),
        times.filter((ms) => ms <= 30000).length + ' / ' + all.length,
        tokens.length
          ? tokens.reduce((a, b) => a + b, 0).toLocaleString()
          : '—',
      ],
    };
  });
  summary.sort((a, b) => b.pass - a.pass || a.latency - b.latency);
  compactTable(
    panel,
    [
      'Choose candidate',
      'Cases',
      'Code',
      'Explanations',
      'Unknown',
      'Median',
      'p95',
      '≤30 s',
      'Tokens',
    ],
    summary.map((s) => s.cells)
  ).id = 'study-ranks';
}

function studyMedian(times) {
  if (!times.length) return undefined;
  const sorted = [...times].sort((a, b) => a - b);
  return (
    (sorted[Math.floor((times.length - 1) / 2)] +
      sorted[Math.floor(times.length / 2)]) /
    2
  );
}
