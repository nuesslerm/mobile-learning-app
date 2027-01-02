// One entry per route file of this feature (its `_layout` is its root, checked by the same test). A new route fails renderBudgets.flow.test until it is listed:
// measure it, then set maxCommits to the settled count plus one; `ready` is the testID its loaded data shows. `knownLeak` names a leak its unmount leaves behind (docs/known-gaps.md).
import type { RouteBudget } from '@lib/flow-test-harness';

export const ROUTE_BUDGETS: Record<string, RouteBudget> = {
  'agents': { path: '/dashboards/agents', maxCommits: 4 },
  'index': { path: '/dashboards', maxCommits: 4 },
  'ci': { path: '/dashboards/ci', maxCommits: 6, ready: 'RunHeadline-cost' },
  'perf': { path: '/dashboards/perf', maxCommits: 6, ready: 'PerfJourneys' },
  'flows': { path: '/dashboards/flows', maxCommits: 6, ready: 'Flows-Library' },
  'infra': { path: '/dashboards/infra', maxCommits: 4 },
  'ci/run/[id]': { path: '/dashboards/ci/run/77', maxCommits: 6, ready: 'RunHeadline-cost' },
  'ci/steps/[id]': { path: '/dashboards/ci/steps/48382571873', maxCommits: 6, ready: 'CiRunSummary' },
  'tests': { path: '/dashboards/tests', maxCommits: 6, ready: 'TestsTab-Content' },
  'traces': { path: '/dashboards/traces', maxCommits: 6, ready: 'TracesTab-Empty' },
  'tests/[id]': { path: '/dashboards/tests/crate-wf%20~%20flow%20~%20pipeline%3A%3Apublished_runs_are_found_by_a_query_over_the_index_and_the_table', maxCommits: 6, ready: 'TestTrend' },
  'ci/step/[id]': { path: '/dashboards/ci/step/core-tests%20(4~6)%20~%20Flow%2C%20typecheck%2C%20lint%20and%20unit%20tests', maxCommits: 6, ready: 'CiStepTrend' },
};
