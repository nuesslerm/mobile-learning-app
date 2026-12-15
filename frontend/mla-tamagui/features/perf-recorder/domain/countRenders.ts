export interface Fiber {
  tag: number;
  flags: number;
  child: Fiber | null;
  sibling: Fiber | null;
  alternate: Fiber | null;
  actualDuration?: number;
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
export function countRenders(first: Fiber | null): number {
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
