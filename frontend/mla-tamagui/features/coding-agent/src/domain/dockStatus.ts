import type { OrchestrationThreadSummary } from '@app/remote-chat-agent-contracts/orchestration';

export type DockStatus =
  | { kind: 'idle' }
  | { kind: 'working'; count: number; title: string }
  | { kind: 'needs-you'; title: string; failed: boolean };

type ThreadLike = Pick<OrchestrationThreadSummary, 'title' | 'latestTurn' | 'session' | 'archivedAt' | 'deletedAt'>;

const isLive = (thread: ThreadLike) => !thread.archivedAt && !thread.deletedAt;
const isRunning = (thread: ThreadLike) =>
  thread.latestTurn?.state === 'running' || thread.session?.status === 'running';
const failed = (thread: ThreadLike) => thread.session?.status === 'error' || thread.latestTurn?.state === 'error';
const needsYou = (thread: ThreadLike) => failed(thread) || thread.session?.status === 'interrupted';

/** One status for the root pill: a failed or stopped run asks for you before a running one shows progress. */
export function deriveDockStatus(threads: readonly ThreadLike[]): DockStatus {
  const live = threads.filter(isLive);
  const stuck = live.find((thread) => needsYou(thread) && !isRunning(thread));
  if (stuck) return { kind: 'needs-you', title: stuck.title, failed: failed(stuck) };
  const running = live.filter(isRunning);
  if (running.length > 0) return { kind: 'working', count: running.length, title: running[0]!.title };
  return { kind: 'idle' };
}

export type ChatLike = { title: string; needsYou: boolean };

/** The pill with the desktop chats counted in: a run or chat that needs you comes first, then the chats mid-turn add to the working count. */
export function withChatActivity(status: DockStatus, chats: readonly ChatLike[]): DockStatus {
  if (status.kind === 'needs-you') return status;
  const waiting = chats.find((chat) => chat.needsYou);
  if (waiting) return { kind: 'needs-you', title: waiting.title, failed: false };
  if (chats.length === 0) return status;
  if (status.kind === 'working') return { ...status, count: status.count + chats.length };
  return { kind: 'working', count: chats.length, title: chats[0]!.title };
}
