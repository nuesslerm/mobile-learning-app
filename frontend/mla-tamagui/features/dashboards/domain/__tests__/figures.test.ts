import { describe, expect, it } from 'vitest';

import { chipState, spreadOf } from '../figures';

describe('spreadOf', () => {
  it('given values below zero, when the spread is taken, then it is positive and a change inside it stays neutral', () => {
    const values = [-7.2, -7.0, -6.9, -6.6, -6.4];

    const spread = spreadOf(values);

    expect(spread).toBeGreaterThan(0);
    expect(chipState(-3, spread)).toBe('inside-spread');
  });
});
