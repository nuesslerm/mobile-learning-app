import type { RouteBudget } from '@lib/flow-test-harness';

export const ROUTE_BUDGETS: Record<string, RouteBudget> = {
  'storage': { path: '/settings/storage', maxCommits: 3 },
};
