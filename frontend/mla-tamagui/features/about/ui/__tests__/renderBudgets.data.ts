import type { RouteBudget } from '@lib/flow-test-harness';

export const ROUTE_BUDGETS: Record<string, RouteBudget> = {
  'about': { path: '/settings/about', maxCommits: 4 },
};
