import test from 'node:test';
import assert from 'node:assert/strict';
import {
  nearestPair,
  pairDifferences,
  pairOptions,
  sameSubmission,
} from './paired.mts';
const pinned = {
  id: 'a',
  model: 'Sol',
  effort: 'low',
  task: 'Workers',
  variant: 'hybrid',
  card: { step: 2 },
  inputHash: 'h2',
  history: ['source', 'second'],
  prompt: 'constructor',
  pipeline: 'Combined',
  fast: false,
};
const sonnet = {
  ...pinned,
  id: 'b',
  model: 'Sonnet',
  effort: 'medium',
  preview: true,
};

test('Given a follow-up, when matching B, then require the exact capture and the entire source sequence', () => {
  assert.equal(sameSubmission(pinned, sonnet), true);
  for (const delta of [
    { task: 'Water' },
    { variant: 'ax' },
    { card: { step: 1 } },
    { inputHash: 'h3' },
    { history: ['other', 'second'] },
    { history: null },
    { history: ['second'] },
  ])
    assert.equal(sameSubmission(pinned, { ...sonnet, ...delta }), false);
  assert.equal(
    sameSubmission({ ...pinned, history: [] }, { ...sonnet, history: [] }),
    false
  );
});

test('Given linked settings, when changing model and then reasoning, then minimize other changes and expose every difference', () => {
  const low = { ...sonnet, effort: 'low', id: 'c' };
  const options = pairOptions([pinned, sonnet, low], pinned);
  const a = options[0];
  const b = nearestPair(options, a, 'Model', 'Sonnet');
  assert.equal(b.row.id, 'c');
  const next = nearestPair(options, b, 'Reasoning', 'medium');
  assert.deepEqual(pairDifferences(a, next), ['Model', 'Reasoning']);
  assert.equal(nearestPair(options, next, 'Layout', 'preview').row.id, 'b');
  assert.equal(nearestPair(options, next, 'Speed', 'Fast'), undefined);
});
