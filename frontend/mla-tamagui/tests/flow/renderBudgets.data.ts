// One entry per route file of app/ that no feature owns (a feature's routes are budgeted in the feature). A new app-level route fails
// renderBudgets.flow.test until it is listed: measure it, then set maxCommits to the settled count plus one.
import type { RouteBudget } from '@lib/flow-test-harness';

export const ROUTE_BUDGETS: Record<string, RouteBudget> = {
  'ds-golden-tests': { path: '/ds-golden-tests', maxCommits: 3 },
  'reader': { path: '/reader', maxCommits: 2, ready: 'LandscapeReader' },
  'settings/index': { path: '/settings', maxCommits: 3 },
  'settings/mascot': { path: '/settings/mascot', maxCommits: 5 },
  'showcase': { path: '/showcase', maxCommits: 4 },
};
