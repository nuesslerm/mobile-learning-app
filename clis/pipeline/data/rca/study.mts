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
  [
    studyModel(r),
    r.effort,
    isInvestigation(r)
      ? (r.phase === 'design' ? 'API example' : 'Reader') +
        ' ' +
        r.promptHash.slice(0, 8)
      : studyPrompt(r),
    r.fast ? 'Fast' : null,
  ]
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
    field === 'rerender'
      ? r.rerender?.pass
      : ['diagram', 'glanceable'].includes(field)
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
  if (studyPrompt(a) === '1.1.0' && studyPrompt(b) === '1.2.0')
    return [
      'Prompt',
      'Draw the water with colored squares',
      'Compare a text example with a small pictogram and a shorter explanation.',
    ];
  if (studyPrompt(a) === '1.1.0' && studyPrompt(b) === '1.3.0')
    return [
      'Prompt',
      'Draw labeled bars and trace the water level',
      'Compare prose with a diagram drawn from three heights. Open either answer to compare Reader versions.',
    ];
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
  const revised = pairs.filter((pair) => pair.every((row) => row.rerender));
  pairedScore(
    link,
    pairs,
    'beginner',
    revised.length ? 'Original Reader' : 'Explanation'
  );
  if (revised.length) pairedScore(link, revised, 'rerender', 'Updated Reader');
  const foot = el('div', link, null, 'change-foot');
  el('span', foot, studyTime({ startedNs: entry.started }) + ' Berlin');
  el('strong', foot, 'Compare →');
}

const investigationRoute = {
  study: 'investigations',
  call: null,
  baseline: null,
  candidate: null,
};

const isInvestigation = (r) => ['investigation', 'design'].includes(r.phase);
function sameCapture(a, b) {
  return (
    a.inputHash &&
    a.inputHash === b.inputHash &&
    a.task === b.task &&
    a.model === b.model &&
    a.variant === b.variant &&
    a.card.step === b.card.step
  );
}

export function investigations(rows) {
  const measured = rows.filter((r) => r.phase && !r.reused);
  const trials = measured.filter((r) => isInvestigation(r) || r.rerender);
  const latest = trials.filter(
    (r) =>
      !trials.some(
        (later) =>
          sameCapture(later, r) && Number(later.startedNs) > Number(r.startedNs)
      )
  );
  return latest.map((row) => ({
    row,
    originals: measured.filter(
      (r) =>
        (r !== row || row.rerender) &&
        sameCapture(r, row) &&
        (r.card.beginner === false || r.card.correctness === false)
    ),
  }));
}

function investigationLink(actions, rows) {
  if (rows.some(isInvestigation))
    go(actions, 'Investigations', 'experiments', investigationRoute, 'primary');
}

function investigationView(rows) {
  const items = investigations(rows);
  const fresh = items.filter(({ row }) => isInvestigation(row));
  const passed = fresh.filter(
    ({ row }) =>
      row.card.correctness === true &&
      (row.rerender?.pass ?? row.card.beginner) === true
  );
  const actions = heading(
    'Investigations',
    passed.length +
      ' of ' +
      fresh.length +
      ' latest answers passed both checks. Related failures share the model, input and step. Speed and effort can differ.'
  );
  go(actions, 'Experiment history', 'experiments', { study: null, call: null });
  const grid = el('div', main, null, 'study-grid change-grid');
  for (const { row, originals } of items.sort(
    (a, b) =>
      a.row.task.localeCompare(b.row.task) ||
      a.row.model.localeCompare(b.row.model) ||
      a.row.card.step - b.row.card.step
  )) {
    const card = el('section', grid, null, 'panel change-card');
    const review = row.rerender || row.reviews?.[0];
    el('span', card, studyLabel(row), 'change-top');
    el('h2', card, studyTask(row) + ' · ' + step(row.card));
    if (row.rerender)
      el('p', card, 'Reader layout change on the original answer.');
    for (const [label, score] of [
      ['Code', row.card.correctness],
      ['Explanation', row.rerender?.pass ?? row.card.beginner],
    ]) {
      const metric = el('div', card, null, 'change-top');
      el('span', metric, label);
      el(
        'strong',
        metric,
        studyVerdict(score),
        score == null ? '' : score ? 'good' : 'bad'
      );
    }
    if (row.recovered)
      el(
        'p',
        card,
        'Recovered from the recorded final event after a receipt check failed.'
      );
    if (!row.card.correctness) el('p', card, studyCodeReason(row));
    if (review?.reason) el('p', card, review.reason);
    const foot = el('div', card, null, 'change-foot');
    el(
      'span',
      foot,
      studyTime(row) + ' Berlin · ' + fmt(row.card.completionMs)
    );
    go(
      foot,
      'Replay →',
      'experiments',
      { ...investigationRoute, call: row.id },
      'more'
    );
    if (originals.length)
      go(
        card,
        'Original failures (' + originals.length + ')',
        'experiments',
        { ...investigationRoute, originals: row.id },
        'more'
      );
  }
  if (history.state?.y) scrollTo(0, history.state.y);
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

function failureView(rows, study, changes, related) {
  const metric = study === 'code' ? 'correctness' : 'beginner';
  const measured = rows.filter((r) => r.phase && !r.reused);
  const judged = measured.filter((r) => typeof r.card[metric] === 'boolean');
  const failed =
    related?.originals ??
    judged
      .filter((r) => r.card[metric] === false)
      .sort((a, b) => Number(b.startedNs) - Number(a.startedNs));
  const unknown = measured.length - judged.length;
  const actions = heading(
    related
      ? studyTask(related.row) + ' · Original failures'
      : cap(study) + ' failures',
    related
      ? studyLabel(related.row) + ' · ' + step(related.row.card)
      : failed.length +
          ' failed out of ' +
          judged.length +
          ' scored' +
          (unknown ? ' · ' + unknown + ' not reviewed' : '') +
          ' · All experiments'
  );
  go(actions, 'Experiment history', 'experiments', { study: null, call: null });
  investigationLink(actions, rows);
  const list = el('div', main, null, 'study-grid change-grid');
  for (const row of failed) failureCard(list, row, changes, related, metric);
  if (history.state?.y) scrollTo(0, history.state.y);
}

function failureCard(list, row, changes, related, metric) {
  const pair = changes.find((c) => c.pairs.some((p) => p.includes(row)));
  const link = go(
    list,
    '',
    'experiments',
    {
      call: row.id,
      originals: related?.row.id,
      baseline: pair?.baseline,
      candidate: pair?.candidate,
      reader: row.rerender ? 'original' : null,
    },
    'panel change-card'
  );
  el('span', link, studyLabel(row), 'change-top');
  el('h2', link, studyTask(row) + ' · ' + step(row.card));
  const reason =
    metric === 'correctness' || (related && row.card.correctness === false)
      ? studyCodeReason(row)
      : row.reviews?.[0]?.reason || row.review;
  el('p', link, reason || 'Reviewer comment unavailable.');
  if (related && row.card.correctness === false && row.reviews?.[0]?.reason)
    el('p', link, row.reviews[0].reason);
  if (row.rerender?.pass && metric === 'beginner')
    el('strong', link, 'Passed on the updated Reader', 'good');
  const foot = el('div', link, null, 'change-foot');
  el('span', foot, studyTime(row) + ' Berlin');
  el('strong', foot, 'Inspect →');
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
  investigationLink(actions, [...groups.values()].flat());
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
      ['code', 'explanation', 'screen', 'custom', 'investigations'].includes(
        params.get('study')
      ))
  ) {
    back.href = urlFor(
      'experiments',
      params.has('call')
        ? ['code', 'explanation', 'investigations'].includes(
            params.get('study')
          )
          ? {
              call: null,
              candidate: null,
              baseline: null,
              originals: params.get('originals'),
            }
          : { call: null }
        : params.has('originals')
          ? investigationRoute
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

function readerMedia(panel, row, version) {
  if (!/^[a-f0-9-]{36}$/.test(row.receipt)) return;
  const preview = version === 'preview';
  const path =
    'clips/' + row.receipt + (version === 'original' ? '' : '-' + version);
  if (row.clip) {
    const video = el('video', panel, null, 'reader-clip');
    video.controls = true;
    video.playsInline = true;
    video.preload = 'metadata';
    video.setAttribute('aria-label', studyTask(row) + ' Reader replay');
    if (row.frames) video.poster = path + '-compact.png';
    video.onerror = () =>
      video.replaceWith(document.createTextNode('Recording unavailable.'));
    video.src = path + '.mp4';
  }
  if (row.frames) {
    const frames = el('details', panel, null, 'judge-frames');
    el(
      'summary',
      frames,
      preview ? 'Preview screenshots' : 'Screens reviewed by the judge'
    );
    for (const mode of ['compact', 'expanded']) {
      const src = path + '-' + mode + '.png';
      const link = el('a', frames, cap(mode) + ' view ↗');
      link.href = src;
      const image = el('img', link);
      image.loading = 'lazy';
      image.style.aspectRatio = '2 / 1';
      image.style.objectFit = 'contain';
      image.alt =
        cap(mode) +
        (preview ? ' Reader preview' : ' Reader image used in the review');
      image.src = src;
    }
  }
}

export function readerVersion(row, reader) {
  if (row.preview && reader === 'preview') return 'preview';
  return row.rerender && reader !== 'original' ? 'updated' : 'original';
}

function studyDetails(opened, pairs, rows) {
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
        row.rerender ? 'Prompt ' + studyPrompt(row) : i ? 'After' : 'Before',
        'experiments',
        { call: row.id, reader: params.get('reader') },
        row === opened ? 'primary' : 'secondary'
      );
      if (row === opened) link.setAttribute('aria-current', 'page');
    });
  const panel = el('section', main, null, 'study-detail');
  const version = readerVersion(opened, params.get('reader'));
  if (opened.rerender || opened.preview) {
    const versions = el('div', panel, null, 'actions reader-versions');
    for (const [label, reader, available] of [
      ['Original Reader', 'original', true],
      ['Updated Reader', 'updated', opened.rerender],
      ['Latest preview', 'preview', opened.preview],
    ]) {
      if (!available) continue;
      const current = reader === version;
      const link = go(
        versions,
        label,
        'experiments',
        { reader },
        current ? 'primary' : 'secondary'
      );
      if (current) link.setAttribute('aria-current', 'page');
    }
    el(
      'p',
      panel,
      version === 'preview'
        ? 'Same answer on the latest layout. No vision score for this preview.'
        : 'Scores apply to this recording only.'
    );
  } else {
    const fix = investigations(rows).find(({ originals }) =>
      originals.includes(opened)
    )?.row;
    if (fix)
      go(
        panel,
        'See the revised explanation → ' + studyLabel(fix),
        'experiments',
        {
          ...investigationRoute,
          call: fix.id,
          reader: fix.rerender ? 'updated' : null,
        },
        'more'
      );
  }
  if (version === 'preview')
    opened = {
      ...opened,
      clip: true,
      frames: true,
      reviews: [],
      review: null,
      card: { ...opened.card, beginner: null },
    };
  if (version === 'updated')
    opened = {
      ...opened,
      ...opened.rerender,
      reviews: [opened.rerender],
      card: { ...opened.card, beginner: opened.rerender.pass },
    };
  if (opened.recovered)
    el(
      'p',
      panel,
      'Recovered from the recorded final event after a receipt check failed.'
    );
  readerMedia(panel, opened, version);
  const answers = el('div', panel, null, 'answer-grid');
  readerExplanation(answers, opened);
  readerCode(answers, opened, studyCodeReason(opened));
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
  if (!params.has('call') && mode === 'investigations') {
    const related = investigations(rows).find(
      ({ row }) => row.id === params.get('originals')
    );
    return related
      ? failureView(rows, mode, changes, related)
      : investigationView(rows);
  }
  if (!params.has('call') && ['code', 'explanation'].includes(mode))
    return failureView(rows, mode, changes);
  return studyRoute(rows, groups, changes);
}

function studyRoute(rows, groups, changes) {
  const names = [...groups.keys()];
  const chosen = (key, fallback) =>
    groups.has(params.get(key)) ? params.get(key) : fallback;
  const preset =
    changes.find((x) =>
      x.pairs.some((pair) => pair.some((row) => row.id === params.get('call')))
    ) || changes[0];
  const before = chosen('baseline', preset?.baseline || names[0]);
  const selectedGroup = names.find((name) =>
    groups.get(name).some((r) => r.id === params.get('call'))
  );
  const after = chosen(
    'candidate',
    (preset && preset.baseline === before ? preset.candidate : selectedGroup) ||
      names[1] ||
      names[0]
  );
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
    if (picked)
      return studyDetails(picked, isInvestigation(picked) ? [] : pairs, rows);
    heading(
      'Answer unavailable',
      'This invocation is missing from this report.'
    );
    return;
  }
  comparisonHeader(selected?.change, left[0], right[0]);
  studySelectors(groups, before, after, !!selected && !manual);
  studyComparison(groups, left, right, pairs, before, after);
}

export function studyFields(r) {
  return {
    Model: studyModel(r),
    Effort: r.effort,
    Prompt: studyPrompt(r),
    Speed: r.fast ? 'Fast' : r.fast === false ? 'Standard' : 'Default',
    Input: r.variant,
    Step: r.card.step === 2 ? 'Follow-up' : 'Initial',
    Study: r.phase || 'Archive',
    Pipeline: r.pipeline,
    Revision: r.prompt.split(' · ')[1] || 'Unknown',
  };
}

export function fieldChoices(groups, current, other, field) {
  const values = studyFields(groups.get(current)[0]);
  const options = new Map();
  for (const [name, rows] of groups) {
    const fields = studyFields(rows[0]);
    const changes = Object.keys(fields).filter(
      (key) => fields[key] !== values[key]
    ).length;
    const cost =
      name === current
        ? -1
        : changes +
          (studyPairs(rows, groups.get(other)).length ? 0 : 20) +
          (name === other ? 10 : 0);
    const value = fields[field];
    if (!options.has(value) || options.get(value).cost > cost)
      options.set(value, { name, cost });
  }
  return options;
}

function studySelectors(groups, before, after, folded) {
  const panel = folded ? el('details', main, null, 'study-options') : main;
  if (folded) el('summary', panel, 'Change settings');
  const strip = el('div', panel, null, 'study-filters');
  el('span', strip, 'Setting');
  el('strong', strip, 'Baseline');
  el('strong', strip, 'Candidate');
  const left = studyFields(groups.get(before)[0]),
    right = studyFields(groups.get(after)[0]);
  for (const field of Object.keys(left)) {
    const sides = [
      ['baseline', before, after],
      ['candidate', after, before],
    ];
    const choices = sides.map(([, value, other]) =>
      fieldChoices(groups, value, other, field)
    );
    if (choices[0].size < 2) continue;
    if (
      field === 'Revision' &&
      ![left, right].some((side) =>
        [...groups.values()].some(
          ([row]) =>
            studyPrompt(row) === side.Prompt &&
            studyFields(row).Revision !== side.Revision
        )
      )
    )
      continue;
    const changed = left[field] !== right[field];
    el('span', strip, field, changed ? 'changed' : '');
    sides.forEach(([key, value], i) => {
      const select = el('select', strip, null, changed ? 'changed' : '');
      select.id = 'study-' + key + '-' + field.toLowerCase();
      select.setAttribute(
        'aria-label',
        (i ? 'Candidate' : 'Baseline') + ' ' + field.toLowerCase()
      );
      for (const [label, option] of choices[i]) {
        const entry = el('option', select, label);
        entry.value = option.name;
        entry.selected = option.name === value;
      }
      select.onchange = () =>
        visit(
          urlFor('experiments', {
            study: 'custom',
            baseline: before,
            candidate: after,
            [key]: select.value,
            call: null,
            y: Math.round(scrollY),
          })
        );
    });
  }
  el(
    'p',
    panel,
    'Only recorded combinations are available. Changing one setting selects the closest matching run. Differences are highlighted.',
    'filter-note'
  );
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
  const updated = pairs.filter(([a, b]) => a.rerender && b.rerender);
  if (updated.length) {
    const note = el('div', main, null, 'reader-change panel');
    el('strong', note, 'Updated Reader · Explanation');
    pairedScore(note, updated, 'rerender', 'Passed');
    go(
      note,
      'Review updated answer →',
      'experiments',
      { call: updated[0][1].id, reader: 'updated' },
      'more'
    );
    el('p', note, 'Original Reader scores are shown below.');
  }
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
        reader: a.rerender ? 'original' : null,
        baseline: before,
        candidate: after,
      });
    go(links, 'After →', 'experiments', {
      call: r.id,
      reader: r.rerender ? 'original' : null,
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
      r.phase,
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
