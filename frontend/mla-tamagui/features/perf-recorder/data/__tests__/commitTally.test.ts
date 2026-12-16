import { describe, expect, it } from 'vitest';
import { createCommitTally } from '../commitTally';

interface F { tag: number; flags: number; child: F | null; sibling: F | null; alternate: F | null; actualDuration?: number }
const fiber = (tag: number, flags: number, child: F | null = null, sibling: F | null = null, alternate: F | null = null): F => ({ tag, flags, child, sibling, alternate });

function tallyOf(...commits: F[]) {
  const hook: { onCommitFiberRoot?: (...a: unknown[]) => void } = {};
  let forwarded = 0;
  hook.onCommitFiberRoot = () => void (forwarded += 1);
  const tally = createCommitTally({ __REACT_DEVTOOLS_GLOBAL_HOOK__: hook });
  commits.forEach((current) => hook.onCommitFiberRoot?.(1, { current }));
  return { tally, forwarded: () => forwarded };
}

describe('commitTally', () => {
  it('given a first mount when drained then every component in the tree counts and the next drain starts over', () => {
    // host root > component > [component, component]
    const root = { ...fiber(3, 0, fiber(0, 1, fiber(0, 1, null, fiber(0, 1)))), actualDuration: 2.5 };
    const { tally, forwarded } = tallyOf(root);
    expect(tally.drain()).toEqual({ commits: 1, renders: 3, renderMs: 2.5 });
    expect(tally.drain()).toEqual({ commits: 0, renders: 0, renderMs: 0 });
    expect(forwarded()).toBe(1);
  });

  it('given an update where one component rendered and a sibling subtree bailed out with stale flags when drained then only the rendered one counts', () => {
    const staleChild = fiber(0, 1);
    const rendered = fiber(0, 1, null, fiber(0, 1, staleChild, null, fiber(0, 1, staleChild)), fiber(0, 0));
    rendered.alternate = fiber(0, 0, null);
    const previousRoot = fiber(3, 0, fiber(0, 0));
    const root = { ...fiber(3, 0, rendered, null, previousRoot), actualDuration: 1 };
    const { tally } = tallyOf(root);
    expect(tally.drain().renders).toBe(2);
  });

  it('given an update that changed nothing below the root when drained then no component counts', () => {
    const child = fiber(0, 1);
    const root = { ...fiber(3, 0, child, null, fiber(3, 0, child)), actualDuration: 0.2 };
    const { tally } = tallyOf(root);
    expect(tally.drain()).toEqual({ commits: 1, renders: 0, renderMs: 0.2 });
  });

  it('given no DevTools hook when drained then every count is zero', () => {
    expect(createCommitTally({}).drain()).toEqual({ commits: 0, renders: 0, renderMs: 0 });
  });
});
