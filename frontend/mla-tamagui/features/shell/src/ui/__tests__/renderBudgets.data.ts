// One entry per route file of this feature (its `_layout` is its root, checked by the same test). A new route fails renderBudgets.flow.test until it is listed:
// measure it, then set maxCommits to the settled count plus one.
import type { RouteBudget } from '@lib/flow-test-harness';

export const ROUTE_BUDGETS: Record<string, RouteBudget> = {
  'showcase': { path: '/showcase', maxCommits: 5 },
  'settings/index': { path: '/settings', maxCommits: 5 },
  'settings/mascot': { path: '/settings/mascot', maxCommits: 5 },
};
