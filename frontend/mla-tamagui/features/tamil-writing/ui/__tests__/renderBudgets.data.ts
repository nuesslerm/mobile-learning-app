// One entry per route file of this feature (its `_layout` is its root, checked by the same test). A new route fails renderBudgets.flow.test until it is listed:
// measure it, then set maxCommits to the settled count plus one. `knownLeak` names a leak its unmount leaves behind (docs/known-gaps.md).
import type { RouteBudget } from '@lib/flow-test-harness';

export const ROUTE_BUDGETS: Record<string, RouteBudget> = {
  '[lessonId]': { path: '/tamil/uyir-1', maxCommits: 4 },
  'all-topics': { path: '/tamil/all-topics', maxCommits: 5 },
  'alphabet': { path: '/tamil/alphabet', maxCommits: 3 },
  'handwriting': { path: '/tamil/handwriting', maxCommits: 4 },
  'index': { path: '/tamil', maxCommits: 4 },
  'lessons/[groupId]/[taskId]': { path: '/tamil/lessons/colors/colors-1', maxCommits: 5 },
  'lessons/[groupId]/index': { path: '/tamil/lessons/colors', maxCommits: 5 },
  'review': { path: '/tamil/review', maxCommits: 3 },
  'tracks/[trackId]': { path: '/tamil/tracks/vowels', maxCommits: 3 },
  'tracks/index': { path: '/tamil/tracks', maxCommits: 3 },
  'write/[subjectId]': { path: '/tamil/write/uyir-a', maxCommits: 4 },
};
