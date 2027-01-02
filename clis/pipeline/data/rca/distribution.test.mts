import test from 'node:test';
import assert from 'node:assert/strict';
import {
  observations,
  comparisonSettings,
  earlierBaseline,
  pairedScores,
  summarizePairs,
  match,
  percentile,
  metrics,
  measure,
  accuracy,
  sequences,
  outcomeCounts,
} from './distribution.mts';

const sample = {
  task: 'flight',
  browser: 'chrome',
  target: 'local',
  mode: 'ax',
  step: 1,
  passed: true,
};
const run = { device: 'browser', sample, spans: [] };

test('Given scored and unscored runs, when grouping outcomes, then each failed press has one cause', () => {
  const rows = [
    run,
    { sample: null },
    { sample: { mode: 'ax', finding: 'unknown' } },
    {
      sample: {
        ...sample,
        passed: false,
        finding: 'Reused the initial answer. Code checks failed. wrong output',
      },
    },
    {
      sample: {
        ...sample,
        passed: false,
        mode: 'hybrid',
        finding: 'Base generation did not finish in the deadline.',
      },
    },
    {
      sample: {
        ...sample,
        passed: false,
        mode: 'hybrid',
        finding: 'RCA reached its 30 s limit before finishing.',
      },
    },
  ];
  assert.deepEqual(outcomeCounts(rows), {
    inputs: [
      { mode: 'ax', count: 2, passed: 1, rate: 50 },
      { mode: 'screenshot', count: 0, passed: 0, rate: undefined },
      { mode: 'hybrid', count: 2, passed: 0, rate: 0 },
    ],
    reasons: [
      ['Generation timeout', 2],
      ['Wrong result or complexity', 1],
    ],
  });
  assert.deepEqual(outcomeCounts([run]).reasons, []);
});

test('Given sparse timings, when measuring p95, then missing values are excluded and nearest rank is used', () => {
  const values = Array.from({ length: 20 }, (_, i) => 20 - i);
  assert.equal(percentile([...values, undefined, NaN]), 19);
  assert.equal(percentile([]), undefined);
  assert.equal(percentile([0, 5]), 5);
  assert.deepEqual(accuracy([run, { sample: null }]), {
    passed: 1,
    count: 1,
    rate: 100,
  });
});

test('Given repeated attempts or different deployments, when matching revisions, then only unique comparable submissions count', () => {
  assert.deepEqual(match([run], [run]), [[run, run]]);
  assert.deepEqual(match([run, run], [run]), []);
  assert.deepEqual(match([run], [run, run]), []);
  assert.deepEqual(match([run], [{ ...run, device: 'ios' }]), []);
  for (const field of Object.keys(sample).filter((k) => k !== 'passed'))
    assert.deepEqual(match([run], [{ ...run, sample: { ...sample, [field]: 'other' } }]), []);
});

test('Given overlapping calls and partial telemetry, when comparing, then each trace uses only matched observations', () => {
  const spans = [
    { kind: 'token', startMs: 150 },
    { kind: 'token', startMs: 130 },
    { kind: 'model', startMs: 105, endMs: 210 },
    { kind: 'model', startMs: 115, endMs: 180 },
    { kind: 'settle', startMs: 120, endMs: 200 },
    { kind: 'settle', startMs: 190, endMs: 290 },
  ];
  const a = { metrics: metrics({ origin: 100, spans }) };
  const b = { metrics: metrics({ origin: 120, spans }) };
  assert.equal(a.metrics.get('Generation · longest call'), 105);
  assert.equal(a.metrics.get('RCA settled'), 190);
  assert.deepEqual(
    measure(
      [
        [a, b],
        [a, { metrics: new Map() }],
      ],
      'First model text'
    ),
    [
      { n: 1, p50: 30, p95: 30 },
      { n: 1, p50: 10, p95: 10 },
    ]
  );
});

test('Given six submissions, when comparing input modes, then split targets and incomplete or duplicate scores cannot distort results', () => {
  const rows = ['ax', 'screenshot', 'hybrid'].flatMap((mode) =>
    [1, 2].map((step) => ({
      ...run,
      sample: {
        ...sample,
        mode,
        step,
        passed: mode === 'ax' ? step === 2 : step === 1,
      },
    }))
  );
  const summary = sequences(rows);
  assert.equal(summary.complete, 1);
  assert.equal(summary.rows[0].recovered, 1);
  assert.equal(summary.rows[1].lost, 1);
  assert.equal(sequences([...rows, run]).complete, 0);
  assert.equal(sequences(rows.slice(1)).complete, 0);
  assert.equal(
    sequences([{ ...run, sample: { ...sample, target: 'hosted' } }, ...rows.slice(1)]).complete,
    0
  );
});

test('Given a retry in the same recording, when the second answer passes then retain the first failure and time each press separately', () => {
  const journey = {
    ...run,
    id: 'one-recording',
    origin: 120,
    secondOriginMs: 20000,
    firstSample: { ...sample, passed: false },
    sample: { ...sample, step: 2 },
    spans: [
      { kind: 'settle', startMs: 920, endMs: 920 },
      { kind: 'settle', startMs: 20120, endMs: 20120 },
    ],
  };
  const presses = observations(journey);
  assert.deepEqual(
    presses.map((r) => metrics(r).get('RCA settled')),
    [800, 120]
  );
  assert.deepEqual(
    presses.map((r) => r.sample.passed),
    [false, true]
  );
  assert.ok(presses.every((r) => r.id === journey.id));
  for (const invalid of [
    { secondOriginMs: 100 },
    { firstSample: null },
    { firstSample: { ...sample, task: 'other' } },
  ]) {
    assert.equal(observations({ ...journey, ...invalid }).length, 1);
  }
  assert.deepEqual(observations(run), [run]);
});

test('Given earlier revisions, when choosing the baseline, then prefer the largest unique scored overlap and newest tie', () => {
  const entry = (task, started, passed = true) => ({ ...run, started, sample: { ...sample, task, passed } });
  const revision = (date, ...tasks) => tasks.map((t) => entry(t, date));
  const groups = new Map([
    ['newer', revision('2027-01-06', 'a', 'b', 'c')],
    ['selected', revision('2027-01-05', 'a', 'b', 'c')],
    ['ambiguous', [...revision('2027-01-04', 'a', 'a', 'b'), entry('c', '2027-01-04', null)]],
    ['best', revision('2027-01-03', 'a', 'b')],
    ['tie', revision('2027-01-02', 'a', 'c')],
    ['last', revision('2027-01-01', 'z')],
  ]);
  assert.equal(earlierBaseline(groups, 'selected'), 'best');
  assert.equal(earlierBaseline(groups, 'tie'), undefined);
});

test('Given mixed verdicts, when comparing scores, then retain recoveries and losses even if net passes are unchanged', () => {
  const make = (values) =>
    values.map((passed, i) => ({ ...run, sample: { ...sample, task: String(i), passed } }));
  const result = summarizePairs(
    pairedScores(make([true, true, false, false, null]), make([true, false, true, false, true]))
  );
  assert.deepEqual(result.counts, [1, 1, 1, 1]);
  assert.equal(result.net, 0);
  assert.equal(result.before.count, 4);
  assert.equal(result.regressed[0][1].sample.task, '1');
  assert.equal(result.recovered[0][1].sample.task, '2');
});

test('Given a split and an incomplete archive, when comparing settings, then show per-stage assignments and only measured usage', () => {
  const split = {
    ...sample,
    pipeline: 'parallel',
    stages: [
      {
        stage: 'code',
        model: 'Sol',
        effort: 'low',
        promptVersion: 'code@1',
        tokens: 12,
      },
      {
        stage: 'explanation',
        model: 'Sonnet',
        effort: 'medium',
        promptVersion: 'teach@2',
      },
    ],
  };
  const settings = comparisonSettings([{ ...run, sample: split }]);
  assert.equal(settings.Pipeline, 'parallel');
  assert.match(settings.Stages, /code · Sol · low · code@1/);
  assert.match(settings.Stages, /explanation · Sonnet · medium · teach@2/);
  assert.equal(settings.Usage, '12 tokens (1/2 measured)');
  assert.equal(comparisonSettings([run]).Usage, 'Unrecorded');
});
test('Given an equal pass rate, when inspecting both directions, then gains and regressions are counted independently', () => {
  const failed = { ...run, sample: { ...sample, passed: false } };
  const tie = summarizePairs([
    [run, failed],
    [failed, run],
  ]);
  assert.equal(tie.net, 0);
  assert.deepEqual(tie.counts, [0, 1, 1, 0]);
  assert.equal(tie.before.rate, 50);
  assert.equal(tie.after.rate, 50);
  assert.deepEqual(summarizePairs([[run, run]]).counts, [1, 0, 0, 0]);
});
