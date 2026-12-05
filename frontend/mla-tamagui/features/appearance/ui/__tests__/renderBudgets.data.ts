import type { RouteBudget } from '@lib/flow-test-harness';

export const ROUTE_BUDGETS: Record<string, RouteBudget> = {
  'appearance': { path: '/settings/appearance', maxCommits: 3 },
};
