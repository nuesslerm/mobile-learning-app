import { describe, expect, it } from 'vitest';
import { createCommitTally } from '../commitTally';

const fiber = (tag: number, flags: number, child: unknown = null, sibling: unknown = null) => ({ tag, flags, child, sibling });

describe('commitTally', () => {
  it('given commits through the hook when drained then it reports commits, rendered components and duration, then starts over', () => {
    const hook: { onCommitFiberRoot?: (...a: unknown[]) => void } = {};
    let forwarded = 0;
    hook.onCommitFiberRoot = () => void (forwarded += 1);
    const tally = createCommitTally({ __REACT_DEVTOOLS_GLOBAL_HOOK__: hook });
    // host root > function component (rendered) > [function component (rendered), function component (bailed out)]
    const tree = { ...fiber(3, 0, fiber(0, 1, fiber(0, 1, null, fiber(0, 0)))), actualDuration: 2.5 };
    hook.onCommitFiberRoot?.(1, { current: tree });
    hook.onCommitFiberRoot?.(1, { current: { ...tree, actualDuration: 1 } });
    expect(tally.drain()).toEqual({ commits: 2, renders: 4, renderMs: 3.5 });
    expect(tally.drain()).toEqual({ commits: 0, renders: 0, renderMs: 0 });
    expect(forwarded).toBe(2);
  });

  it('given no DevTools hook when drained then every count is zero', () => {
    expect(createCommitTally({}).drain()).toEqual({ commits: 0, renders: 0, renderMs: 0 });
  });
});
