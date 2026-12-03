// One entry per route file of this feature (its `_layout` is its root, checked by the same test). A new route fails renderBudgets.flow.test until it is listed:
// measure it, then set maxCommits to the settled count plus one. `knownLeak` names a leak its unmount leaves behind (docs/known-gaps.md).
import type { RouteBudget } from '@lib/flow-test-harness';

export const ROUTE_BUDGETS: Record<string, RouteBudget> = {
  '[threadId]': { path: '/coding-agent/thread-1', maxCommits: 5 },
  '[threadId]/settings': { path: '/coding-agent/thread-1/settings', maxCommits: 5 },
  'about': { path: '/coding-agent/about', maxCommits: 4 },
  'appearance-settings': { path: '/coding-agent/appearance-settings', maxCommits: 3 },
  'browser-settings': { path: '/coding-agent/browser-settings', maxCommits: 3 },
  'index': { path: '/coding-agent', maxCommits: 5 },
  'native-chat-settings': { path: '/coding-agent/native-chat-settings', maxCommits: 3 },
  'notifications': { path: '/coding-agent/notifications', maxCommits: 3 },
  'runs/[runId]': { path: '/coding-agent/runs/run-1', maxCommits: 4 },
  'settings': { path: '/coding-agent/settings', maxCommits: 4 },
  'source-control': { path: '/coding-agent/source-control', maxCommits: 3 },
  'terminal-settings': { path: '/coding-agent/terminal-settings', maxCommits: 3 },
  'troubleshoot': { path: '/coding-agent/troubleshoot', maxCommits: 4 },
  'voice-settings': { path: '/coding-agent/voice-settings', maxCommits: 3 },
};
