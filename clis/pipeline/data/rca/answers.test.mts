import test from 'node:test';
import assert from 'node:assert/strict';
import { exampleText } from './answers.mts';

test('Given labeled bars, when opening the example, then use the lower wall and preserve non-basin answers', () => {
  assert.match(
    exampleText('Example', 'Basin: 4 1 2'),
    /2 − 1 = 1 unit of water/
  );
  assert.match(
    exampleText('Example', 'Basin: 2 0 4'),
    /2 − 0 = 2 units of water/
  );
  assert.equal(exampleText('Example', 'Basin: 2 3 2'), 'Basin: 2 3 2');
  assert.equal(exampleText('Takeaway', 'Basin: 2 0 4'), 'Basin: 2 0 4');
});

import { trialRecording, studyCodeReason } from './answers.mts';
const control = {
  id: 'test',
  actual: ['Sol'],
  task: 'sum',
  preview: true,
  clip: true,
  card: { correctness: false, beginner: false, completionMs: 5500, step: 2 },
  checks: [true, false],
  first: 400,
  codeAvailableMs: 3300,
  rerender: { pass: true, identity: 'judge', reason: 'Clear on review.' },
};
test('Given a later rendering, when switching views, then keep the original verdict separate and never promote a preview', () => {
  const base = trialRecording(control);
  assert.equal(base.trial.row.card.beginner, false);
  const updated = trialRecording(control, 'updated');
  assert.equal(updated.trial.row.card.beginner, true);
  assert.equal(updated.sample.passed, false);
  const preview = trialRecording(control, 'preview');
  assert.equal(preview.trial.row.card.beginner, null);
  assert.equal(preview.trial.row.reviews.length, 0);
  assert.equal(base.trial.row.card.beginner, false);
  assert.throws(
    () => trialRecording({ ...control, preview: false }, 'preview'),
    /unavailable/
  );
  assert.match(studyCodeReason(control), /code checks/);
});
test('Given a review-only clip, when building the timeline, then no render or stream time is inferred from model completion', () => {
  const run = trialRecording(control);
  assert.deepEqual(
    run.spans.map((s) => [s.kind, s.startMs]),
    [
      ['model', 0],
      ['token', 400],
      ['stream', 3300],
      ['completion', 5500],
    ]
  );
  assert.equal(run.sample.step, 2);
  assert.equal(run.spans[0].endMs, 5500);
  assert.equal(trialRecording({ ...control, reused: true }).spans.length, 0);
});

test('Given overlapping stages, when the explanation arrives first, then retain independent parser milestones and exclude reuse', () => {
  const spans = [
    { name: 'solution', kind: 'model', startMs: 1, endMs: 1200 },
    { name: 'explanation', kind: 'model', startMs: 3, endMs: 900 },
    { name: 'Explanation parsed', kind: 'stream', startMs: 210, endMs: 210 },
    { name: 'Code parsed', kind: 'stream', startMs: 840, endMs: 840 },
    { name: 'Stages complete', kind: 'completion', startMs: 1200, endMs: 1200 },
  ];
  const sample = { ...control, spans, pipeline: 'Parallel' };
  const replay = trialRecording(sample);
  assert.deepEqual(replay.spans, spans);
  assert.match(replay.trial.meta, /Parallel/);
  assert.deepEqual(
    trialRecording({ ...sample, reused: true, spans: [] }).spans,
    []
  );
});

test('Given a scored test suite, when a mutant survives, then report its specific missed behavior', () => {
  const row = { ...control, task: 'quote', codeReason: 'Missed carriage returns' };
  assert.equal(studyCodeReason(row), 'Missed carriage returns');
});
