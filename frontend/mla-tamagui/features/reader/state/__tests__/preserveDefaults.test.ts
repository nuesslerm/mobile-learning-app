import { expect, it } from 'vitest';
import { defaults } from '../../domain/reading';
import { preserveDefaults } from '../preserveDefaults';

it('Given two known solutions, When defaults change, Then existing custom and inherited settings survive and new solutions use the new preset', () => {
  const custom = { ...defaults, size: '16' };
  const old = { preset: defaults, overrides: { original: custom } };
  const next = { ...defaults, size: '14' };

  const overrides = preserveDefaults(old, ['original', 'fork']);
  const size = (id: string) => (overrides[id] ?? next).size;

  expect(['original', 'fork', 'future'].map(size)).toEqual(['16', '11', '14']);
  expect(old.overrides).toEqual({ original: custom });
});
