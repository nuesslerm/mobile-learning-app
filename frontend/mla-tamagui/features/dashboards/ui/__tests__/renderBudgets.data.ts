// One entry per route file of this feature (its `_layout` is its root, checked by the same test). A new route fails renderBudgets.flow.test until it is listed:
// measure it, then set maxCommits to the settled count plus one; `ready` is the testID its loaded data shows. `knownLeak` names a leak its unmount leaves behind (docs/known-gaps.md).
import type { RouteBudget } from '@lib/flow-test-harness';

export const ROUTE_BUDGETS: Record<string, RouteBudget> = {
  'agents': { path: '/dashboards/agents', maxCommits: 4 },
  'index': { path: '/dashboards', maxCommits: 4 },
  'ci': { path: '/dashboards/ci', maxCommits: 6, ready: 'CiRunHistory' },
  'perf': { path: '/dashboards/perf', maxCommits: 6, ready: 'PerfJourneys' },
  'infra': { path: '/dashboards/infra', maxCommits: 4 },
  'ci/run/[id]': { path: '/dashboards/ci/run/48221136618', maxCommits: 6 },
  'ci/step/[id]': { path: '/dashboards/ci/step/iOS%20simulator%20sample%201%20~%20Run%20learner%20journeys', maxCommits: 6, ready: 'CiStepTrend' },
};
