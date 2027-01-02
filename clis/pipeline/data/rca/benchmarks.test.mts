import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import {
  benchmarkDays,
  benchmarkIndex,
  benchmarkTotals,
  matchingBenchmarks,
  submissionGroups,
  reviewSummary,
} from './benchmarks.mts';
import { observations, accuracy } from './distribution.mts';

const fixture = new URL(
  '../../../../docs/plans/rca-reader/benchmarks/snapshot.json',
  import.meta.url
);
const { recordings, experiments } = JSON.parse(readFileSync(fixture, 'utf8'));
const index = (archive, rows) => benchmarkIndex(archive, rows, observations);
const history = index(recordings, experiments);
const flatten = (groups) => groups.flatMap((g) => g.tests);

test('Given both catalogs, when opening history, then preserve every named test and device without counting controls', () => {
  assert.equal(history.length, 68);
  for (const [device, count, total] of [
    ['ios', 19, 41],
    ['browser', 49, 421],
  ]) {
    const groups = history.filter((g) => g.device === device);
    assert.equal(groups.length, count);
    assert.equal(flatten(groups).length, total);
  }
  assert.equal(new Set(flatten(history).map((t) => t.id)).size, 462);
  const recent = history.filter((g) => g.source === 'study');
  assert.equal(recent.length, 7);
  assert.equal(history[0].name, 'Show the JavaScript constructor call');
  const tests = flatten(recent);
  assert.equal(tests.length, 16);
  assert.equal(tests.filter((t) => t.checks.Explanation === false).length, 12);
  assert.equal(tests.filter((t) => t.checks.Code === false).length, 0);
  assert.equal(benchmarkTotals(tests).recordings, 14);
});

test('Given follow-ups and ungraded journeys, when counting submissions, then keep the historical denominator separate', () => {
  const past = flatten(history.filter((g) => g.source === 'archive'));
  assert.equal(past.length, 446);
  assert.equal(benchmarkTotals(past).failed, 137);
  assert.equal(benchmarkTotals(past).recordings, 102);
  const submissions = recordings.flatMap(observations);
  assert.equal(submissions.length, 558);
  const { passed, count } = accuracy(submissions);
  assert.deepEqual([passed, count], [340, 490]);
  assert.ok(past.every((t) => !('Explanation' in t.checks)));
});

test('Given a new change and a revision, when loading out of order, then preserve its hypothesis, attempts and grades', () => {
  const base = {
    id: 'a',
    benchmark: {
      name: 'Check the invariant',
      hypothesis: 'Fewer contradictions',
    },
    promptHash: 'new',
    phase: 'live',
    model: 'new-solver',
    effort: 'low',
    task: 'river',
    startedNs: '1000000',
    card: { step: 1, correctness: false, beginner: true },
  };
  const follow = {
    ...base,
    id: 'b',
    parent: { answer: { key: 'a' } },
    startedNs: '3000000',
    card: { step: 2, correctness: true, beginner: true },
  };
  const [change] = index(
    [],
    [follow, base, { ...base, id: 'c', reused: true }]
  );
  assert.equal(change.hypothesis, base.benchmark.hypothesis);
  assert.deepEqual(
    change.tests.map((t) => t.steps.map((s) => s.id)),
    [['a', 'b']]
  );
  assert.equal(benchmarkTotals(change.tests).failed, 0);
  assert.deepEqual(change.tests[0].models, ['new-solver']);
});

test('Given overlapping failures, missing reviews and a preview, when counting latest answers, then count a failed test once and never infer a pass', () => {
  const rows = [
    { correctness: false, beginner: false },
    { correctness: true, beginner: null },
    { correctness: true, beginner: true },
  ].map((card, i) => ({
    id: String(i),
    phase: 'demo',
    task: 'test',
    card,
    startedNs: '1000000',
    rerender: { pass: true },
  }));
  const [g] = index([], rows);
  assert.deepEqual(g.tests[0].failed, ['Code', 'Explanation']);
  assert.deepEqual(benchmarkTotals(g.tests), {
    tests: 3,
    scored: 2,
    unknown: 1,
    failed: 1,
    rate: 0.5,
    recordings: 0,
  });
  assert.equal(benchmarkTotals([g.tests[1]]).rate, null);
});

test('Given identical labels on different devices or revisions, when indexing, then keep each identity and its recording', () => {
  const sample = {
    experiment: 'retest',
    revision: '123456789a',
    task: 'a',
    passed: true,
    step: 1,
  };
  const r = {
    id: 'first',
    sample,
    device: 'browser',
    spans: [],
    available: true,
  };
  const groups = index(
    [
      r,
      { ...r, id: 'second', device: 'ios' },
      { ...r, id: 'third', sample: { ...sample, revision: '123456789b' } },
    ],
    []
  );
  assert.equal(groups.length, 3);
  assert.equal(flatten(groups).filter((t) => t.available).length, 3);
});

test('Given different failures in a group, when combining filters, then match the same test and recompute its rate', () => {
  const tests = index(
    [],
    ['Sol', 'Sonnet'].map((model, n) => ({
      id: model,
      model,
      startedNs: '20000',
      phase: 'temp',
      effort: n ? 'medium' : 'low',
      task: n ? 'water' : 'workers',
      card: { correctness: !!n, beginner: !n },
    }))
  );
  assert.equal(
    matchingBenchmarks(tests, { model: 'Sol', failed: 'Explanation' }).length,
    0
  );
  assert.equal(
    matchingBenchmarks(tests, { model: 'Sol', problem: 'water' }).length,
    0
  );
  const [g] = matchingBenchmarks(tests, {
    model: 'Sonnet',
    effort: 'medium',
    problem: 'water',
    rate: 'all',
    failed: 'Explanation',
    device: 'browser',
  });
  assert.deepEqual(
    g.tests.map((t) => t.id),
    ['Sonnet']
  );
  assert.equal(g.totals.rate, 1);
});
test('Given one history, when sorting or selecting device, then the oldest and newest tests can be reached from either direction', () => {
  assert.equal(matchingBenchmarks(history, { device: 'ios' }).length, 19);
  assert.equal(matchingBenchmarks(history, { device: 'browser' }).length, 49);
  const reversed = matchingBenchmarks(history, { order: 'oldest' });
  assert.equal(reversed[0].started, history.at(-1).started);
  assert.equal(reversed.at(-1).started, history[0].started);
});

test('Given old harness-only records, when inspecting all submissions, then keep the ungraded observations out of both verdicts', () => {
  const groups = submissionGroups(
    recordings.flatMap(observations),
    (r) => r.sample?.experiment
  );
  assert.deepEqual(benchmarkTotals(flatten(groups)), {
    tests: 558,
    scored: 490,
    failed: 150,
    unknown: 68,
    rate: 150 / 490,
    recordings: recordings.flatMap(observations).filter((r) => r.available)
      .length,
  });
  assert.equal(
    flatten(matchingBenchmarks(groups, { failed: 'Answer' })).length,
    150
  );
  assert.equal(
    flatten(matchingBenchmarks(groups, { failed: 'Explanation' })).length,
    0
  );
});
test('Given overlapping Reader verdicts, when opening reviews, then check each denominator independently and retain unknowns', () => {
  const recent = history.filter((g) => g.source === 'study');
  assert.deepEqual(reviewSummary(recent, 'Explanation'), {
    count: 16,
    failed: 12,
    unknown: 0,
    rate: 75,
  });
  assert.equal(reviewSummary(recent, 'Code').rate, 0);
  const items = [
    {
      tests: [
        { checks: { Code: false, Explanation: false } },
        { checks: { Code: true } },
      ],
    },
  ];
  assert.deepEqual(reviewSummary(items, 'Explanation'), {
    count: 1,
    failed: 1,
    unknown: 1,
    rate: 100,
  });
  assert.equal(reviewSummary(items, 'Code').rate, 50);
  assert.equal(reviewSummary(items, 'Consistency').rate, null);
});

test('Given tests spanning Berlin midnight, when filtering by date, then only that day contributes to counts, failure rate and latest time', () => {
  const tests = [
    { ...history[0].tests[0], started: '2027-01-01T23:00:00Z', scored: true, failed: ['Code'] },
    { ...history[0].tests[0], started: '2027-01-01T22:59:59Z', scored: true, failed: [] },
    { ...history[0].tests[0], started: null },
  ];
  const groups = [{ ...history[0], tests }];
  const [day] = matchingBenchmarks(groups, { date: '2027-01-01', rate: 'none' });
  assert.deepEqual(day.tests, [tests[1]]);
  assert.equal(day.started, tests[1].started);
  assert.equal(day.totals.failed, 0);
  assert.equal(matchingBenchmarks(groups, { date: '2027-01-01', failed: 'Code' }).length, 0);
  assert.deepEqual(flatten(matchingBenchmarks(groups, { date: '2027-01-02' })), [tests[0]]);
  assert.deepEqual(flatten(matchingBenchmarks(groups, {})), tests);
});

test('Given clock changes, when listing Berlin dates, then yesterday is the previous calendar date even without runs', () => {
  const tests = [
    { started: '2026-03-28T23:15:00Z' },
    { started: '2026-03-28T22:59:59Z' },
    { started: '2026-03-28T20:00:00Z' },
    { started: 'unknown' },
  ];
  assert.deepEqual(benchmarkDays(tests, Date.parse('2026-03-29T22:05:00Z')), [
    '2026-03-30', '2026-03-29', '2026-03-28',
  ]);
  assert.deepEqual(benchmarkDays([], Date.parse('2026-10-25T22:50:00Z')), [
    '2026-10-25', '2026-10-24',
  ]);
});
