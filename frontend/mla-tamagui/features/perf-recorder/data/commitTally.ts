import type { EventTally, RenderTally } from '../domain/ports';
import { coalesceCommits, type CommitRecord } from '../domain/coalesce';
import { countRenders, type Fiber } from '../domain/countRenders';
import type { RenderTotals } from '../domain/sample';

interface Root {
  current: Fiber;
}
interface DevtoolsHook {
  onCommitFiberRoot?: (...args: unknown[]) => void;
}

/** Counts React commits, the components that rendered in them and their duration, through the DevTools hook React calls after each commit. */
export function createCommitTally(globalScope: { __REACT_DEVTOOLS_GLOBAL_HOOK__?: DevtoolsHook } = globalThis as { __REACT_DEVTOOLS_GLOBAL_HOOK__?: DevtoolsHook }, now: () => number = Date.now): RenderTally & { events: EventTally } {
  let totals: RenderTotals = { commits: 0, renders: 0, renderMs: 0 };
  let records: CommitRecord[] = [];
  const hook = globalScope.__REACT_DEVTOOLS_GLOBAL_HOOK__;
  if (hook) {
    const original = hook.onCommitFiberRoot?.bind(hook);
    hook.onCommitFiberRoot = (id: unknown, root: unknown, ...rest: unknown[]) => {
      const current = (root as Root).current;
      const rendered = current.alternate && current.alternate.child === current.child ? 0 : countRenders(current.child);
      const ms = current.actualDuration ?? 0;
      if (rendered > 0 && records.length < 2000) records.push({ t: Math.round(now() - ms), renders: rendered, ms });
      totals = { commits: totals.commits + 1, renders: totals.renders + rendered, renderMs: totals.renderMs + (current.actualDuration ?? 0) };
      original?.(id, root, ...rest);
    };
  }
  return {
    events: {
      drain() {
        const drained = coalesceCommits(records);
        records = [];
        return drained;
      },
    },
    drain() {
      const drained = { ...totals, renderMs: Math.round(totals.renderMs * 100) / 100 };
      totals = { commits: 0, renders: 0, renderMs: 0 };
      return drained;
    },
  };
}
