import { describe, expect, it } from 'vitest';

import { countIn, rangeForSpan, spansFor, stripOf } from '../timeWindow';

const HOUR = 3600;
const T0 = 1_796_000_000;

describe('range pills over the strip', () => {
  it('given a history of two days, when the spans are offered, then the four longest spans under two days are offered with All and the longer ones are left out', () => {
    const strip = stripOf([T0, T0 + 48 * HOUR]);

    expect(spansFor(strip).map((s) => s.id)).toEqual(['3h', '6h', '12h', '1d', 'all']);
  });

  it('given a run every hour for two days, when 12H is picked, then the window holds the newest half day of runs', () => {
    const strip = stripOf(Array.from({ length: 49 }, (_, i) => T0 + i * HOUR));

    const range = rangeForSpan(strip, 12 * HOUR);

    expect(range?.end).toBe(23);
    expect(countIn(strip, range)).toBeGreaterThanOrEqual(12);
    expect(countIn(strip, range)).toBeLessThanOrEqual(15);
  });

  it('given any strip, when All is picked, then the range is the whole history', () => {
    expect(rangeForSpan(stripOf([T0, T0 + HOUR]), null)).toBeNull();
  });
});
