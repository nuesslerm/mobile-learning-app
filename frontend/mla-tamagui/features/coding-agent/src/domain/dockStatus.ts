import type { OrchestrationThreadSummary } from '@app/remote-chat-agent-contracts/orchestration';

export type DockStatus =
  | { kind: 'idle' }
  | { kind: 'working'; count: number; title: string }
  | { kind: 'needs-you'; title: string };

type ThreadLike = Pick<OrchestrationThreadSummary, 'title' | 'latestTurn' | 'session' | 'archivedAt' | 'deletedAt'>;

const isLive = (thread: ThreadLike) => !thread.archivedAt && !thread.deletedAt;
const isRunning = (thread: ThreadLike) =>
  thread.latestTurn?.state === 'running' || thread.session?.status === 'running';
const needsYou = (thread: ThreadLike) =>
  thread.session?.status === 'error' || thread.session?.status === 'interrupted' || thread.latestTurn?.state === 'error';

/** One status for the root pill: a failed or stopped run asks for you before a running one shows progress. */
export function deriveDockStatus(threads: readonly ThreadLike[]): DockStatus {
  const live = threads.filter(isLive);
  const stuck = live.find((thread) => needsYou(thread) && !isRunning(thread));
  if (stuck) return { kind: 'needs-you', title: stuck.title };
  const running = live.filter(isRunning);
  if (running.length > 0) return { kind: 'working', count: running.length, title: running[0]!.title };
  return { kind: 'idle' };
}

/** The pill with the desktop chats that are mid-turn counted in: a run that needs you still comes first. */
export function withWorkingChats(status: DockStatus, titles: readonly string[]): DockStatus {
  if (status.kind === 'needs-you' || titles.length === 0) return status;
  if (status.kind === 'working') return { ...status, count: status.count + titles.length };
  return { kind: 'working', count: titles.length, title: titles[0]! };
}
