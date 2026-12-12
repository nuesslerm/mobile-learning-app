import type { RouteBudget } from '@lib/flow-test-harness';

export const ROUTE_BUDGETS: Record<string, RouteBudget> = {
  'notifications': { path: '/settings/notifications', maxCommits: 3 },
};
