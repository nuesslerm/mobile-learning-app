// Earlier experiments exported phase and treatment, without a display name.
function benchmarkChange(row) {
  if (row.benchmark?.name) return row.benchmark;
  if (!row.phase || row.phase === 'exploration') return;
  const prompt = row.prompt?.split(' · ')[0];
  switch (row.phase) {
    case 'routine':
      if (prompt === 'answer@1.0.0') return;
      return { name: 'Keep the Python entry point' };
    case 'teaching':
      if (row.fast) return { name: 'Enable Fast mode on Sol' };
      if (prompt === 'answer@1.0.0' || row.fast === false) return;
      return { name: 'Teach with smaller examples' };
    case 'refinement':
      if (prompt === 'answer@1.1.0') return;
      return { name: 'Draw water using coloured squares' };
    case 'diagram':
      if (prompt === 'answer@1.1.0') return;
      return { name: 'Label the bars and trace trapped water' };
    case 'investigation':
      return { name: 'Explain decisions with worked examples' };
    case 'design':
      return { name: 'Show the JavaScript constructor call' };
    default:
      return { name: row.hypothesis || row.phase };
  }
}

function benchmarkModel(model) {
  if (!model) return 'Unrecorded';
  if (/minimax/i.test(model)) return 'MiniMax';
  if (/deepseek/i.test(model)) return 'DeepSeek';
  if (/sonnet/i.test(model)) return 'Sonnet';
  if (/\bsol\b/i.test(model)) return 'Sol';
  if (/astra/i.test(model)) return 'Astra';
  return model;
}

function recordedModels(run) {
  const calls = run.spans.filter((s) => s.kind === 'model' && !s.route);
  return [...new Set(calls.map((s) => benchmarkModel(s.name)))];
}

export function benchmarkChecks(row) {
  if (!row.card) return { Answer: row.sample?.passed };
  const c = row.card;
  const checks = { Code: c.correctness, Explanation: c.beginner };
  if (c.consistency != null) checks.Consistency = c.consistency;
  return checks;
}

function benchmarkTest(id, steps, models, effort, started) {
  const last = steps.at(-1);
  const checks = benchmarkChecks(last);
  const failed = Object.keys(checks).filter((key) => checks[key] === false);
  return {
    id,
    steps,
    last,
    started,
    models: models.length ? models : ['Unrecorded'],
    effort: effort || 'Unrecorded',
    task: last.sample?.task ?? last.task,
    available: steps.some((s) => s.available || s.clip),
    checks,
    failed,
    scored: !!failed.length || Object.values(checks).every((v) => v === true),
  };
}

export function benchmarkTotals(tests) {
  const scored = tests.filter((t) => t.scored).length;
  const failed = tests.filter((t) => t.failed.length).length;
  return {
    tests: tests.length,
    scored,
    failed,
    unknown: tests.length - scored,
    rate: scored ? failed / scored : null,
    recordings: tests.filter((t) => t.available).length,
  };
}

function benchmarkTrials(rows) {
  const byId = new Map(rows.filter((r) => !r.reused).map((r) => [r.id, r]));
  const parents = new Set();
  const trials = [];
  for (const row of byId.values()) {
    const change = benchmarkChange(row);
    if (!change || change.role === 'control') continue;
    const steps = [row];
    let child = row;
    while (child.parent?.answer?.key) {
      const parent = byId.get(child.parent.answer.key);
      if (
        !parent ||
        parent.task !== row.task ||
        parent.proposal !== row.proposal ||
        parent.card.step >= child.card.step ||
        steps.includes(parent)
      )
        break;
      parents.add(parent.id);
      steps.unshift(parent);
      child = parent;
    }
    trials.push({ row, change, steps });
  }
  return trials.filter(({ row }) => !parents.has(row.id));
}

export function benchmarkIndex(recordings, rows, submissions) {
  const groups = new Map();
  function add(source, name, revision, device, series, test, hypothesis) {
    const id = JSON.stringify([source, series, revision, device]);
    if (!groups.has(id))
      groups.set(id, {
        id,
        source,
        name,
        revision,
        device,
        hypothesis,
        tests: [],
      });
    groups.get(id).tests.push(test);
  }
  for (const r of recordings) {
    const name = r.sample?.experiment;
    if (!name) continue;
    const steps = submissions(r);
    add(
      'archive',
      name.replace(/ · (web|ios)$/i, ''),
      r.sample.revision || r.sha,
      r.device,
      name,
      benchmarkTest(
        r.id,
        steps,
        recordedModels(steps.at(-1)),
        r.sample.effort,
        r.started
      )
    );
  }
  for (const { row, change, steps } of benchmarkTrials(rows)) {
    const models = row.stages?.map((s) => s.model) ?? [row.model];
    const ms = Number(row.startedNs) / 1e6;
    const started = Number.isFinite(ms)
      ? new Date(ms).toISOString()
      : row.started;
    add(
      'study',
      change.name,
      change.revision || row.promptHash || row.revision,
      row.device || 'browser',
      [change.id || row.proposal, change.name],
      benchmarkTest(
        row.id,
        steps,
        [...new Set(models.map(benchmarkModel))],
        row.effort,
        started
      ),
      change.hypothesis || row.hypothesis
    );
  }
  const newest = (a, b) =>
    Date.parse(b.started) - Date.parse(a.started) || a.id.localeCompare(b.id);
  for (const g of groups.values()) {
    g.tests.sort(newest);
    g.started = g.tests[0].started;
  }
  return [...groups.values()].sort(newest);
}

const berlinDay = new Intl.DateTimeFormat('sv-SE', {
  timeZone: 'Europe/Berlin',
});
const dateOf = (r) =>
  Number.isFinite(Date.parse(r.started))
    ? berlinDay.format(Date.parse(r.started))
    : '';

export function benchmarkDays(tests, now = Date.now()) {
  const today = berlinDay.format(now);
  // Step back one calendar day, even when Berlin clocks change.
  const prior = new Date(today + 'T00:00:00Z');
  prior.setUTCDate(prior.getUTCDate() - 1);
  const yesterday = prior.toISOString().slice(0, 10);
  const days = new Set(tests.map(dateOf).filter(Boolean));
  days.delete(today);
  days.delete(yesterday);
  return [today, yesterday, ...[...days].sort().reverse()];
}

export function matchingBenchmarks(index, filters) {
  const match = (t) =>
    (!filters.date || dateOf(t) === filters.date) &&
    (!filters.model || t.models.includes(filters.model)) &&
    (!filters.effort || filters.effort === t.effort) &&
    (!filters.problem || filters.problem === t.task) &&
    (!filters.failed || t.failed.includes(filters.failed));
  const result = [];
  for (const group of index) {
    if (filters.device && group.device !== filters.device) continue;
    const tests = group.tests.filter(match);
    if (!tests.length) continue;
    const totals = benchmarkTotals(tests);
    const rate = totals.rate;
    const band =
      rate === null
        ? 'unknown'
        : rate === 0
          ? 'none'
          : rate === 1
            ? 'all'
            : 'some';
    if (filters.rate && filters.rate !== band) continue;
    result.push({ ...group, tests, totals, started: tests[0].started });
  }
  return result.sort(
    (a, b) =>
      (filters.order === 'oldest' ? 1 : -1) *
        (Date.parse(a.started) - Date.parse(b.started)) ||
      a.id.localeCompare(b.id)
  );
}

export function submissionGroups(rows, nameOf) {
  const groups = new Map();
  for (const row of rows) {
    const name = nameOf(row);
    const id = JSON.stringify([name, row.device]);
    if (!groups.has(id))
      groups.set(id, { id, name, device: row.device, tests: [] });
    groups
      .get(id)
      .tests.push(
        benchmarkTest(
          row.id + '/' + (row.sample?.step || 0),
          [row],
          recordedModels(row),
          row.sample?.effort,
          row.started
        )
      );
  }
  return [...groups.values()];
}

export function reviewSummary(groups, check) {
  const tests = groups.flatMap((g) => g.tests);
  const known = tests.filter((t) => typeof t.checks[check] === 'boolean');
  const failures = known.filter((t) => t.checks[check] === false);
  return {
    count: known.length,
    failed: failures.length,
    unknown: tests.length - known.length,
    rate: known.length ? (100 * failures.length) / known.length : null,
  };
}
