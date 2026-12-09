// One entry per route file of this feature (its `_layout` is its root, checked by the same test). A new route fails renderBudgets.flow.test until it is listed:
// measure it, then set maxCommits to the settled count plus one. `knownLeak` names a leak its unmount leaves behind (docs/known-gaps.md).
import type { RouteBudget } from '@lib/flow-test-harness';

export const ROUTE_BUDGETS: Record<string, RouteBudget> = {
  'agents': { path: '/dashboards/agents', maxCommits: 4 },
  'index': { path: '/dashboards', maxCommits: 4 },
  'ci': { path: '/dashboards/ci', maxCommits: 6 },
  'perf': { path: '/dashboards/perf', maxCommits: 6 },
  'infra': { path: '/dashboards/infra', maxCommits: 4 },
  'ci/run/[id]': { path: '/dashboards/ci/run/48221136618', maxCommits: 6 },
};
