// One entry per route file of this feature (its `_layout` is its root, checked by the same test). A new route fails renderBudgets.flow.test until it is listed:
// measure it, then set maxCommits to the settled count plus one. `knownLeak` names a leak its unmount leaves behind (docs/known-gaps.md).
import type { RouteBudget } from '@lib/flow-test-harness';

export const ROUTE_BUDGETS: Record<string, RouteBudget> = {
  '[id]': { path: '/leetcode/two-sum', maxCommits: 7 },
  '[id]/description': { path: '/leetcode/two-sum/description', maxCommits: 6 },
  '[id]/history': { path: '/leetcode/two-sum/history', maxCommits: 2 },
  '[id]/problem': { path: '/leetcode/two-sum/problem', maxCommits: 4 },
  '[id]/rename': { path: '/leetcode/two-sum/rename', maxCommits: 6 },
  '[id]/reset-code': { path: '/leetcode/two-sum/reset-code', maxCommits: 4 },
  '[id]/submission/[submissionId]': { path: '/leetcode/two-sum/submission/submission-1', maxCommits: 2 },
  '[id]/unsaved': { path: '/leetcode/two-sum/unsaved', maxCommits: 4 },
  'collection': { path: '/leetcode/library/collection', maxCommits: 6 },
  'contest': { path: '/leetcode/library/contest', maxCommits: 3 },
  'glass-prototype': { path: '/leetcode/glass-prototype', maxCommits: 2 },
  'glass-prototype.ios': { exempt: 'The SwiftUI implementation only mounts on iOS. The web harness exercises the redirect at the same path.' },
  'library': { path: '/', maxCommits: 3, outsideRoot: 'the app home at / shows it, outside the /leetcode layout' },
  'login': { path: '/leetcode/login', maxCommits: 4 },
  'settings': { path: '/leetcode/settings', maxCommits: 4 },
  'toolbar': { path: '/leetcode/toolbar', maxCommits: 3 },
};
