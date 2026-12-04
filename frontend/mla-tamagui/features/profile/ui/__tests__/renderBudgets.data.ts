import type { RouteBudget } from '@lib/flow-test-harness';

export const ROUTE_BUDGETS: Record<string, RouteBudget> = {
  'profile': { path: '/settings/profile', maxCommits: 3 },
};
