import { readerVersion, studyCodeReason } from './answers.mts';
import test from 'node:test';
import assert from 'node:assert/strict';
import {
  studyPairs,
  investigations,
  fieldChoices,
  studyFields,
  studyChanges,
  pairedResult,
} from './study.mts';

const base = {
  model: 'sonnet',
  effort: 'medium',
  prompt: 'answer@1.0.0 · digest',
  phase: 'teaching',
  match: 'water',
  card: { step: 1, correctness: true, beginner: false },
  startedNs: '20',
  reviews: [{ diagram: true, glanceable: false }],
};
const revision = { ...base, prompt: 'answer@1.1.0 · next', startedNs: '30' };

test('Given recorded settings in reverse order, when listing tweaks, then compare the prompt with its own baseline', () => {
  const changes = studyChanges(
    new Map([
      ['after', [revision]],
      ['old study', [{ ...base, phase: 'routine' }]],
      ['before', [base]],
    ])
  );
  assert.deepEqual(
    changes.map((r) => [r.baseline, r.candidate, r.pairs.length]),
    [['before', 'after', 1]]
  );
});
test('Given speed and prompt both varied, when comparing Fast, then require a common prompt revision', () => {
  const speed = { ...revision, fast: true, promptHash: 'b' };
  const changes = studyChanges(
    new Map([
      ['fast', [speed]],
      ['standard', [{ ...speed, fast: false }]],
      ['other', [{ ...base, promptHash: 'a' }]],
    ])
  );
  assert.deepEqual(
    changes.filter((r) => r.change[0] === 'Speed').map((r) => r.baseline),
    ['standard']
  );
});
test('Given duplicate or missing observations, when pairing trials, then exclude ambiguous pairs on either side', () => {
  const unique = { ...base, match: 'other' };
  assert.deepEqual(studyPairs([base, base, unique], [revision, unique]), [
    [unique, unique],
  ]);
  assert.deepEqual(studyPairs([base], [revision, revision]), []);
  assert.deepEqual(studyPairs([base], [{ ...revision, match: null }]), []);
});
test('Given one missing review, when comparing outcomes, then keep the code pair and exclude the unreviewed explanation', () => {
  const pairs = [
    [base, revision],
    [base, { card: { correctness: false, beginner: null } }],
  ];
  assert.deepEqual(pairedResult(pairs, 'correctness'), {
    counts: [2, 1],
    n: 2,
  });
  assert.deepEqual(pairedResult(pairs, 'beginner'), { counts: [0, 0], n: 1 });
  assert.deepEqual(pairedResult(pairs, 'diagram'), { counts: [1, 1], n: 1 });
  assert.deepEqual(pairedResult(pairs, 'glanceable'), { counts: [0, 0], n: 1 });
});
test('Given passing vectors but a missing judge interface, when inspecting code, then identify the required callable', () => {
  assert.match(
    studyCodeReason({
      task: 'water',
      card: { algorithm: true, interface: false, correctness: false },
    }),
    /Solution\.trap/
  );
  assert.match(
    studyCodeReason({
      task: 'workers',
      card: { retained: false },
      checks: [true, null, true, true],
    }),
    /imports/
  );
  assert.match(studyCodeReason(base), /passed/);
});

test('Given mixed trials, when changing just effort, then choose a recorded run with matching input and preserve the other settings', () => {
  const groups = new Map([
    ['before', [base]],
    ['after', [revision]],
    ['off-topic', [{ ...revision, effort: 'high', match: 'oranges' }]],
    ['paired', [{ ...revision, effort: 'high', fast: true }]],
  ]);
  assert.equal(studyFields(revision).Prompt, '1.1.0');
  assert.equal(studyFields(revision).Revision, 'next');
  const choices = fieldChoices(groups, 'after', 'before', 'Effort');
  assert.equal(choices.get('medium').name, 'after');
  assert.equal(choices.get('high').name, 'paired');
});

test('Given a revised Reader, when scoring the rerender, then preserve both original failures and the new pass', () => {
  const left = { ...revision, phase: 'diagram', rerender: { pass: false } };
  const right = {
    ...left,
    prompt: 'answer@1.3.0 · bars',
    rerender: { pass: true },
  };
  const [change] = studyChanges(
    new Map([
      ['bars', [right]],
      ['old', [left]],
    ])
  );
  assert.equal(change.baseline, 'old');
  assert.deepEqual(pairedResult(change.pairs, 'beginner'), {
    counts: [0, 0],
    n: 1,
  });
  assert.deepEqual(pairedResult(change.pairs, 'rerender'), {
    counts: [0, 1],
    n: 1,
  });
});

test('Given a new investigation, when finding the original failures, then match the model and exact capture step without rewriting the verdict', () => {
  const prior = {
    ...base,
    task: 'workers',
    inputHash: 'capture',
    variant: 'hybrid',
  };
  const revised = {
    ...prior,
    phase: 'investigation',
    effort: 'low',
    card: { step: 1, correctness: true, beginner: true },
  };
  const codeOnly = { ...prior, card: { step: 1, correctness: false } };
  const rows = [
    prior,
    codeOnly,
    revised,
    { ...prior, reused: true },
    { ...prior, inputHash: 'other' },
    { ...prior, model: 'other' },
    { ...prior, card: { step: 2, beginner: false } },
  ];
  assert.deepEqual(investigations(rows), [
    { row: revised, originals: [prior, codeOnly] },
  ]);
  assert.equal(prior.card.beginner, false);
});

test('Given a Reader-only fix, when inspecting the investigation, then keep the original failure linked to the same answer', () => {
  const row = { ...base, inputHash: 'capture', rerender: { pass: true } };
  assert.deepEqual(investigations([row]), [{ row, originals: [row] }]);
});

test('Given a second design pass, when viewing the latest evidence, then link the failed trial and the original answer separately', () => {
  const prior = { ...base, task: 'workers', inputHash: 'capture' };
  const trial = { ...prior, phase: 'investigation', startedNs: '31' };
  const latest = {
    ...trial,
    phase: 'design',
    startedNs: '45',
    card: { step: 1, correctness: true, beginner: true },
  };
  assert.deepEqual(investigations([prior, latest, trial]), [
    { row: latest, originals: [prior, trial] },
  ]);
});

test('Given a later ungraded preview, when sharing the judged answer, then keep the recorded review selected unless the link requests the preview', () => {
  const row = { preview: true, rerender: { pass: false } };
  assert.equal(readerVersion(row, null), 'updated');
  assert.equal(readerVersion(row, 'preview'), 'preview');
  assert.equal(readerVersion(row, 'original'), 'original');
  assert.equal(readerVersion({}, 'preview'), 'original');
});
