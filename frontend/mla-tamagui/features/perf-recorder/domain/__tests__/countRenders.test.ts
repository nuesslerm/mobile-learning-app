import { describe, expect, it } from 'vitest';
import { countRenders, type Fiber } from '../countRenders';

const fiber = (tag: number, flags: number, child: Fiber | null = null, sibling: Fiber | null = null, alternate: Fiber | null = null): Fiber => ({ tag, flags, child, sibling, alternate });

describe('countRenders', () => {
  it('given a first mount when counted then every component in the tree counts', () => {
    const tree = fiber(0, 1, fiber(0, 1, null, fiber(0, 1)));
    expect(countRenders(tree)).toBe(3);
  });

  it('given an update where a sibling subtree bailed out with stale flags when counted then only the component that did work counts', () => {
    const stale = fiber(0, 1);
    const bailedOut = fiber(0, 0, stale, null, fiber(0, 0, stale));
    const updated = fiber(0, 1, null, bailedOut, fiber(0, 0));
    expect(countRenders(updated)).toBe(1);
  });

  it('given host components only when counted then nothing counts', () => {
    expect(countRenders(fiber(5, 1, fiber(5, 1)))).toBe(0);
  });
});
