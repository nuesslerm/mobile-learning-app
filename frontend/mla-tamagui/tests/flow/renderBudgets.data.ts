// One entry per route file of app/ that no feature owns (a feature's routes are budgeted in the feature). A new app-level route fails
// renderBudgets.flow.test until it is listed: measure it, then set maxCommits to the settled count plus one.
import type { RouteBudget } from '@lib/flow-test-harness';

export const ROUTE_BUDGETS: Record<string, RouteBudget> = {
  'blind75': { path: '/blind75', maxCommits: 3 },
  'charts-spike': { exempt: 'draws with Skia, which jsdom cannot load (the Skia flow tier covers charts)' },
  'gallery': { path: '/gallery', maxCommits: 3 },
  'showcase': { path: '/showcase', maxCommits: 4 },
};
