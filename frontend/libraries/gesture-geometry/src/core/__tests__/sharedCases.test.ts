import { readFileSync } from 'node:fs';
import { describe, it, expect } from 'vitest';

import { strokeSamples, transformPath } from '../strokePath.js';

type Pair = [number, number];
type Case = {
  what: string;
  op: 'samples' | 'transform';
  points: Pair[];
  curve?: boolean;
  perSegment?: number;
  transform?: { truncate?: number; reverse?: boolean; scale?: number; offset?: Pair; wobble?: number; wobbleSeed?: number };
  expect?: Pair[];
  error?: string;
};

const file: { tolerance: number; cases: Case[] } = JSON.parse(
  readFileSync(new URL('../../../../../../libraries/gesture/cases.json', import.meta.url), 'utf8'),
);

const run = (c: Case): Pair[] => {
  const points = c.points.map(([x, y]) => ({ x, y }));
  const result =
    c.op === 'samples'
      ? strokeSamples(points, { curve: c.curve, samplesPerSegment: c.perSegment })
      : transformPath(points, { ...c.transform, offset: c.transform?.offset && { x: c.transform.offset[0], y: c.transform.offset[1] } });
  return result.map(({ x, y }): Pair => [x, y]);
};

describe('given the shared stroke cases (libraries/gesture/cases.json)', () => {
  it.each(file.cases)('when $op runs, then $what', (c) => {
    if (c.error !== undefined) {
      expect(() => run(c)).toThrow(c.error);
      return;
    }
    const got = run(c);
    const want = c.expect ?? [];
    expect(got).toHaveLength(want.length);
    got.forEach(([x, y], i) => {
      expect(Math.abs(x - want[i]![0])).toBeLessThanOrEqual(file.tolerance);
      expect(Math.abs(y - want[i]![1])).toBeLessThanOrEqual(file.tolerance);
    });
  });
});
