import type { RouteBudget } from '@lib/flow-test-harness';

export const ROUTE_BUDGETS: Record<string, RouteBudget> = {
  'reader': { path: '/reader', maxCommits: 2, ready: 'LandscapeReader' },
};
