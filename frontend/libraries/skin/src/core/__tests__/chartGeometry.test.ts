import { describe, expect, it } from 'vitest';

import { breakpointOf } from '../breakpoints';
import { axisScale, chartSummary, nearestIndex } from '../charts/geometry';

describe('chart geometry', () => {
  it('Given frame times between 12 and 22 ms and a rule at 16.7, When a scale from zero is made, Then it starts at 0 and ends on the round step of 10 above 22', () => {
    const scale = axisScale([12, 22], [16.7], true);

    expect(scale.min).toBe(0);
    expect(scale.ticks).toEqual([0, 10, 20, 30]);
  });

  it('Given one flat value, When a scale is made, Then it still has a span to draw on', () => {
    const scale = axisScale([4, 4]);

    expect(scale.max).toBeGreaterThan(scale.min);
  });

  it('Given five points, When the finger is a third of the way across, Then the nearest is the second', () => {
    expect(nearestIndex(0.33, 5)).toBe(1);
    expect(nearestIndex(1.4, 5)).toBe(4);
  });

  it('Given values, When summarised, Then the sentence names the count, the ends and the extremes', () => {
    expect(chartSummary([3, 9, 6], (v) => `${v}s`)).toBe('3 points, from 3s to 6s; low 3s, high 9s.');
  });
});

describe('breakpoints', () => {
  it('Given window widths, When classed, Then under 600 is compact, under 1024 regular, and from 1024 wide', () => {
    expect([390, 599, 600, 1023, 1024, 1280].map(breakpointOf)).toEqual(['compact', 'compact', 'regular', 'regular', 'wide', 'wide']);
  });
});
