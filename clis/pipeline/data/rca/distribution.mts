const modes = ['ax', 'screenshot', 'hybrid'];
export const labels = ['AX', 'Screenshot', 'Hybrid'];
const keyOf = (r) => {
  const s = r.sample;
  if (!r.device || !s?.task || !s.target || !s.browser || !modes.includes(s.mode) || ![1, 2].includes(s.step))
    return;
  return JSON.stringify([s.task, s.browser, s.target, r.device, s.mode, s.step]);
};
function unique(items) {
  const map = new Map();
  for (const item of items) {
    const key = keyOf(item);
    if (key) map.set(key, map.has(key) ? null : item);
  }
  return map;
}
export function match(a, b) {
  const ref = unique(a);
  return [...unique(b)].flatMap(([key, run]) => (run && ref.get(key) ? [[ref.get(key), run]] : []));
}
export function percentile(values, p = 0.95) {
  const sorted = values.filter(Number.isFinite).sort((a, b) => a - b);
  return sorted[Math.ceil(sorted.length * p) - 1];
}
export function accuracy(rows) {
  const scored = rows.filter((r) => typeof r.sample?.passed === 'boolean');
  const passed = scored.filter((r) => r.sample.passed).length;
  return {
    passed,
    count: scored.length,
    rate: scored.length ? (100 * passed) / scored.length : undefined,
  };
}
export function failureCause(sample) {
  if (sample?.passed !== false) return;
  const reason = sample.finding ?? '';
  if (/deadline|reached its .*limit|timed out/i.test(reason)) return 'Generation timeout';
  if (/TypeScript/i.test(reason)) return 'Missing TypeScript solution';
  if (/document body missing|AX exposed interface/i.test(reason)) return 'Missing source text';
  if (/design constraints|module loading|inclusive validity/i.test(reason)) return 'Missed requirements';
  if (/wrong output|wrong result|quadratic time/i.test(reason)) return 'Wrong result or complexity';
  if (/\w+Error:/.test(reason)) return 'Runtime error';
  if (sample.status === 'failed' || sample.missing?.length) return 'Incomplete answer';
  if (sample.checks?.total > sample.checks?.passed) return 'Other failed checks';
  return 'Unclassified';
}

export function outcomeCounts(rows) {
  const reasons = new Map();
  for (const { sample } of rows) {
    const cause = failureCause(sample);
    if (cause) reasons.set(cause, (reasons.get(cause) ?? 0) + 1);
  }
  return {
    inputs: modes.map((mode) => ({
      mode,
      ...accuracy(rows.filter((r) => r.sample?.mode === mode)),
    })),
    reasons: [...reasons].sort(([a, x], [b, y]) => y - x || a.localeCompare(b)),
  };
}

// Two scores can share one video. The time spent reading between presses is not model latency.
export function observations(run) {
  const { firstSample: first, sample: last, secondOriginMs: split } = run;
  if (
    first?.step !== 1 ||
    last?.step !== 2 ||
    !Number.isFinite(run.origin) ||
    !Number.isFinite(split) ||
    split <= run.origin ||
    ['experiment', 'revision', 'task', 'browser', 'target', 'mode'].some((key) => first[key] !== last[key])
  )
    return [run];
  return [
    {
      ...run,
      sample: first,
      spans: run.spans.filter((s) => s.startMs < split),
    },
    {
      ...run,
      origin: split,
      spans: run.spans.filter((s) => s.startMs >= split),
    },
  ];
}

export function metrics(r) {
  const values = new Map();
  const first = (name, value) => {
    if (Number.isFinite(value) && value >= 0) values.set(name, Math.min(value, values.get(name) ?? Infinity));
  };
  const last = (name, value) => {
    if (Number.isFinite(value) && value >= 0) values.set(name, Math.max(value, values.get(name) ?? 0));
  };
  for (const s of r.spans) {
    const duration = s.endMs - s.startMs;
    if (s.kind === 'model') {
      const role = s.route || s.detail?.includes(' · route · ') ? 'Routing' : 'Generation';
      last(role + ' · longest call', duration);
      last(role + ' · ' + s.name, duration);
    }
    if (s.kind === 'device') last('Harness · ' + s.name, duration);
    if (!Number.isFinite(r.origin)) continue;
    const t = s.startMs - r.origin;
    if (s.kind === 'capture' && s.name === 'RCA receipt') first('RCA receipt', s.endMs - r.origin);
    if (s.kind === 'token') first('First model text', t);
    if (s.kind === 'delta') first('First RCA delta', t);
    if (s.kind === 'stream') first('Stream · ' + s.name, t);
    if (s.kind === 'paint') first('Reader observed', t);
    if (s.kind === 'reader') first(s.name, t);
    if (s.kind === 'settle') last('RCA settled', s.endMs - r.origin);
  }
  return values;
}
export function measure(pairs, name) {
  const valid = pairs.filter(([a, b]) => a.metrics.has(name) && b.metrics.has(name));
  return [0, 1].map((i) => {
    const xs = valid.map((pair) => pair[i].metrics.get(name));
    return { n: xs.length, p50: percentile(xs, 0.5), p95: percentile(xs) };
  });
}

// An input comparison needs both submissions for all three modes on the same deployment.
export function sequences(items) {
  const cases = new Map();
  for (const r of items) {
    if (!keyOf(r)) continue;
    const s = r.sample;
    const key = JSON.stringify([s.task, s.browser, s.target, r.device]);
    if (!cases.has(key)) cases.set(key, new Map());
    const group = cases.get(key);
    const slot = s.mode + s.step;
    group.set(slot, group.has(slot) || typeof s.passed !== 'boolean' ? null : r);
  }
  const complete = [...cases.values()].filter((g) => g.size === 6 && [...g.values()].every(Boolean));
  return {
    total: cases.size,
    complete: complete.length,
    rows: modes.map((mode) => {
      const first = complete.map((g) => g.get(mode + 1));
      const last = complete.map((g) => g.get(mode + 2));
      const passed = (r) => r.sample.passed;
      const calls = [...first, ...last].flatMap((r) => r.spans.filter((s) => s.kind === 'model'));
      return {
        first: accuracy(first),
        last: accuracy(last),
        recovered: last.filter((r, i) => passed(r) && !passed(first[i])).length,
        lost: last.filter((r, i) => !passed(r) && passed(first[i])).length,
        unsolved: last.filter((r, i) => !passed(r) && !passed(first[i])).length,
        calls: calls.length,
        duration: calls.reduce((sum, c) => sum + c.endMs - c.startMs, 0),
      };
    }),
  };
}

export function pairedScores(baseline, candidate) {
  return match(baseline, candidate).filter((pair) => pair.every((r) => typeof r.sample.passed === 'boolean'));
}

export function earlierBaseline(ordered, selected) {
  const candidate = ordered.get(selected);
  if (!candidate) return;
  let best,
    max = 0;
  let earlier = false;
  for (const [name, items] of ordered) {
    if (name === selected) {
      earlier = true;
      continue;
    }
    if (!earlier || Date.parse(items[0].started) >= Date.parse(candidate[0].started)) continue;
    const count = pairedScores(items, candidate).length;
    if (count > max) {
      best = name;
      max = count;
    }
  }
  return best;
}

export function summarizePairs(pairs) {
  const recovered = pairs.filter(([a, b]) => !a.sample.passed && b.sample.passed);
  const regressed = pairs.filter(([a, b]) => a.sample.passed && !b.sample.passed);
  const before = accuracy(pairs.map((pair) => pair[0])),
    after = accuracy(pairs.map((pair) => pair[1]));
  return {
    before,
    after,
    recovered,
    regressed,
    net: after.passed - before.passed,
    counts: [
      before.passed - regressed.length,
      recovered.length,
      regressed.length,
      before.count - before.passed - recovered.length,
    ],
  };
}

export function comparisonSettings(rows) {
  const distinct = (values) =>
    [...new Set(values.filter((v) => typeof v === 'string' && v))].join(', ') ||
    'Unrecorded';
  const stages = rows.flatMap((r) => r.sample?.stages ?? r.stages ?? []);
  const models = rows.flatMap((r) => [
    r.sample?.model,
    ...r.spans.filter((s) => s.kind === 'model' && !s.route).map((s) => s.name),
  ]);
  const value = (key) => distinct(rows.map((r) => r.sample?.[key]));
  const usage = rows.flatMap((r) => {
    const parts = r.sample?.stages ?? r.stages ?? [];
    return parts.length && parts.some((s) => Number.isFinite(s.tokens))
      ? parts.map((s) => s.tokens)
      : [r.sample?.tokens];
  });
  const known = usage.filter(Number.isFinite);
  return {
    Revision: distinct(rows.map((r) => r.sample?.revision || r.sha)),
    Model: distinct([...models, ...stages.map((s) => s.model)]),
    Reasoning: value('effort'),
    Prompt: value('promptVersion'),
    Pipeline: value('pipeline'),
    Stages: distinct(
      stages.map((s) =>
        [s.stage || s.name, s.model, s.effort, s.promptVersion, s.speed]
          .filter(Boolean)
          .join(' · ')
      )
    ),
    Usage: known.length
      ? known.reduce((a, b) => a + b, 0).toLocaleString('en-US') +
        ' tokens (' +
        known.length +
        '/' +
        usage.length +
        ' measured)'
      : 'Unrecorded',
  };
}
