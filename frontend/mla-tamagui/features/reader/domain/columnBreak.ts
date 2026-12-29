import type { CodeSection } from './answer';

export function columnBreak(sections: readonly CodeSection[], visibleSteps?: readonly string[]): number {
  const heights = sections.map(({ step, lines }) => visibleSteps && !visibleSteps.includes(step) ? 3 : lines.length);
  const total = heights.reduce((sum, height) => sum + height, 0);
  let split = sections.length;
  let smallestGap = Infinity;
  let left = 0;
  for (let i = 1; i < heights.length; i++) {
    left += heights[i - 1];
    const gap = Math.abs(total - 2 * left);
    if (gap < smallestGap) {
      smallestGap = gap;
      split = i;
    }
  }
  return split;
}
