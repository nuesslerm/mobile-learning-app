import { expect, it } from 'vitest';
import { defaults } from '../reading';
import { changeOptions, preserveDefaults, readingOptions } from '../preferences';

it('Given two known solutions, When defaults change, Then existing custom and inherited settings survive and new solutions use the new preset', () => {
  const custom = { ...defaults, size: '16' };
  const old = { preset: defaults, overrides: { original: custom } };
  const next = { ...defaults, size: '14' };

  const overrides = preserveDefaults(old, ['original', 'fork']);
  const size = (id: string) => (overrides[id] ?? next).size;

  expect(['original', 'fork', 'future'].map(size)).toEqual(['16', '12', '14']);
  expect(old.overrides).toEqual({ original: custom });
});

it('Given versions with conflicting sizes, when adjusting a follow-up, then typography is shared and formatting stays local', () => {
  const state = {
    preset: defaults, order: [], anchors: {}, focus: false,
    overrides: { original: { ...defaults, size: '14' }, revised: { ...defaults, size: '10' } },
  };
  expect(readingOptions(state, 'revised', 'original').size).toBe('14');
  const next = { ...defaults, size: '16', explanationSize: '2', density: 'Dense' };
  const shared = { ...state, overrides: changeOptions(state, 'revised', 'original', next) };
  expect(readingOptions(shared, 'original', 'original')).toMatchObject({ size: '16', explanationSize: '2', density: 'Medium' });
  expect(readingOptions(shared, 'next', 'original')).toMatchObject({ size: '16', explanationSize: '2' });
  expect(readingOptions(shared, 'revised', 'original')).toEqual(next);
  expect(readingOptions(shared, 'unrelated', 'unrelated')).toEqual(defaults);
});
