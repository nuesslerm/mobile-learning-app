import type { RenderTally } from '../domain/ports';
import type { RenderTotals } from '../domain/sample';

interface Fiber {
  tag: number;
  flags: number;
  child: Fiber | null;
  sibling: Fiber | null;
  alternate: Fiber | null;
  actualDuration?: number;
}
interface Root {
  current: Fiber;
}
interface DevtoolsHook {
  onCommitFiberRoot?: (...args: unknown[]) => void;
}

const PERFORMED_WORK = 1;
const COMPONENT_TAGS = new Set([0, 1, 11, 14, 15]); // function, class, forwardRef, memo, simple memo

const isComponent = (fiber: Fiber) => COMPONENT_TAGS.has(fiber.tag);

function countAll(fiber: Fiber): number {
  let renders = isComponent(fiber) ? 1 : 0;
  for (let child = fiber.child; child; child = child.sibling) renders += countAll(child);
  return renders;
}

/** The components that rendered in a commit, found as React DevTools does: a mounted fiber counts with its whole subtree, an updated one when
 * it did work, and a subtree whose first child did not change was skipped (its flags are left over from an earlier commit). */
function countRenders(first: Fiber | null): number {
  let renders = 0;
  for (let fiber = first; fiber; fiber = fiber.sibling) {
    const previous = fiber.alternate;
    if (!previous) {
      renders += countAll(fiber);
      continue;
    }
    if (isComponent(fiber) && (fiber.flags & PERFORMED_WORK) !== 0) renders += 1;
    if (fiber.child !== previous.child) renders += countRenders(fiber.child);
  }
  return renders;
}

/** Counts React commits, the components that rendered in them and their duration, through the DevTools hook React calls after each commit. */
export function createCommitTally(globalScope: { __REACT_DEVTOOLS_GLOBAL_HOOK__?: DevtoolsHook } = globalThis as { __REACT_DEVTOOLS_GLOBAL_HOOK__?: DevtoolsHook }): RenderTally {
  let totals: RenderTotals = { commits: 0, renders: 0, renderMs: 0 };
  const hook = globalScope.__REACT_DEVTOOLS_GLOBAL_HOOK__;
  if (hook) {
    const original = hook.onCommitFiberRoot?.bind(hook);
    hook.onCommitFiberRoot = (id: unknown, root: unknown, ...rest: unknown[]) => {
      const current = (root as Root).current;
      const rendered = current.alternate && current.alternate.child === current.child ? 0 : countRenders(current.child);
      totals = { commits: totals.commits + 1, renders: totals.renders + rendered, renderMs: totals.renderMs + (current.actualDuration ?? 0) };
      original?.(id, root, ...rest);
    };
  }
  return {
    drain() {
      const drained = { ...totals, renderMs: Math.round(totals.renderMs * 100) / 100 };
      totals = { commits: 0, renders: 0, renderMs: 0 };
      return drained;
    },
  };
}
