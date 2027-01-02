const reviewModel = (model) =>
  ({
    'claude-sonnet-5-5': 'Sonnet 5.5',
    'gpt-6.2-sol': 'Sol 6.2',
    'gpt-6.3-astra': 'Astra 6.3',
  })[model] || model;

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

export function readerExplanation(parent, row) {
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
      el('p', full, exampleText(key, text), 'answer-copy');
    }
  }
  for (const judge of row.reviews || []) {
    const verdict = el('div', box, null, 'answer-verdict');
    el('strong', verdict, 'Vision review · ' + reviewModel(judge.identity));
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

export function readerCode(parent, row, reason) {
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
        (row.task === 'workers' || row.category === 'design'
          ? ' requirements confirmed'
          : ' test cases passed')
    );
  el('p', verdict, reason);
  const failed = checks.flatMap((v, i) => (v === false ? [i + 1] : []));
  if (failed.length)
    el('p', verdict, 'Failed test numbers: ' + failed.join(', '));
}

export function exampleText(key, text) {
  const match =
    key === 'Example' && /^Basin: ([1-4]) ([0-3]) ([1-4])$/.exec(text);
  if (!match) return text;
  const [left, floor, right] = match.slice(1).map(Number);
  const level = Math.min(left, right);
  if (floor >= level) return text;
  return (
    'Heights ' +
    [left, floor, right].join(', ') +
    '. Lower wall minus middle bar gives ' +
    level +
    ' − ' +
    floor +
    ' = ' +
    (level - floor) +
    (level - floor === 1 ? ' unit' : ' units') +
    ' of water.'
  );
}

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
  if (c.correctness === false)
    return row.checks?.includes(false)
      ? 'Failed code checks'
      : 'Code check failed without a recorded reason';
  if (c.correctness === true) return 'Passed checks';
  return 'Unscored';
}

export function studyCodeReason(row) {
  if (row.codeReason) return row.codeReason;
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

export function readerVersion(row, reader) {
  if (row.preview && reader === 'preview') return 'preview';
  return row.rerender && reader !== 'original' ? 'updated' : 'original';
}

export function scoredRendering(row, version) {
  if (version === 'original') return row;
  const reviewed = version === 'updated' ? row.rerender : null;
  return {
    ...row,
    clip: reviewed ? reviewed.clip : true,
    frames: reviewed ? reviewed.frames : true,
    reviews: reviewed ? [reviewed] : [],
    review: reviewed?.reason,
    card: { ...row.card, beginner: reviewed?.pass ?? null },
  };
}

export function trialRecording(row, requested) {
  const version = readerVersion(row, requested || 'original');
  if (requested && requested !== version)
    throw Error('This rendering is unavailable.');
  const graded = scoredRendering(row, version);
  const c = graded.card;
  const model = row.actual?.join(', ') || row.model;
  const meta = [
    row.pipeline,
    row.model,
    row.effort,
    row.prompt,
    row.fast ? 'Fast' : null,
    row.tokens != null ? row.tokens + ' tokens' : null,
  ]
    .filter(Boolean)
    .join(' · ');
  const spans = trialSpans(row, c, model, meta);
  const { passed, finding } = trialVerdict(c);
  const started = Number(row.startedNs) / 1e6;
  return {
    id: row.id,
    title: row.task,
    started: Number.isFinite(started)
      ? new Date(started).toISOString()
      : row.started,
    device: row.device || 'browser',
    origin: 0,
    offset: 0,
    spans,
    sample: {
      finding: finding ? finding + ' failed. See the individual checks.' : '',
      experiment: row.benchmark?.name || row.phase || 'Reader trial',
      revision: row.revision,
      task: row.task,
      mode: row.variant,
      step: c.step,
      passed,
      target: row.target || 'local',
    },
    trial: {
      row: graded,
      version,
      meta,
      model,
      hasUpdated: !!row.rerender,
      hasPreview: !!row.preview,
    },
  };
}

function trialSpans(row, c, model, meta) {
  const spans = [];
  if (Array.isArray(row.spans)) spans.push(...row.spans);
  else if (!row.reused) {
    if (Number.isFinite(c.completionMs))
      spans.push({
        name: model || 'Model',
        kind: 'model',
        requestId: row.receipt,
        startMs: 0,
        endMs: c.completionMs,
        failed: c.generated === false,
        detail: meta,
      });
    for (const [name, kind, t, detail] of [
      [
        'First provider text',
        'token',
        row.first,
        'First provider text received, before parsing or display.',
      ],
      [
        'Code parsed',
        'stream',
        row.codeAvailableMs,
        'The parser extracted the code. Display time was not recorded.',
      ],
      [
        'CLI complete',
        'completion',
        c.completionMs,
        'Completion of the model invocation. Reader settlement was not recorded.',
      ],
    ])
      if (Number.isFinite(t))
        spans.push({ name, kind, startMs: t, endMs: t, detail });
  }
  return spans;
}

function trialVerdict(c) {
  const scores = [c.correctness, c.beginner, c.consistency].slice(
    0,
    c.consistency == null ? 2 : 3
  );
  const passed = scores.includes(false)
    ? false
    : scores.every((s) => s === true)
      ? true
      : null;
  const finding = [
    c.correctness === false ? 'Code' : null,
    c.beginner === false ? 'Explanation' : null,
    c.consistency === false ? 'Agreement' : null,
  ]
    .filter(Boolean)
    .join(' + ');
  return { passed, finding };
}
