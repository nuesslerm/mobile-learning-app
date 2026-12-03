// One entry per route file of this feature (its `_layout` is its root, checked by the same test). A new route fails renderBudgets.flow.test until it is listed:
// measure it, then set maxCommits to the settled count plus one. `knownLeak` names a leak its unmount leaves behind (docs/known-gaps.md).
import type { RouteBudget } from '@lib/flow-test-harness';

export const ROUTE_BUDGETS: Record<string, RouteBudget> = {
  'about': { path: '/settings/about', maxCommits: 4 },
  'appearance': { path: '/settings/appearance', maxCommits: 3 },
  'index': { path: '/settings', maxCommits: 3 },
  'notifications': { path: '/settings/notifications', maxCommits: 3 },
  'profile': { path: '/settings/profile', maxCommits: 3 },
  'storage': { path: '/settings/storage', maxCommits: 3 },
};
