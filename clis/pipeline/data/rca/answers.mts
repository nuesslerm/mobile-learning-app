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
        (row.task === 'workers'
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
