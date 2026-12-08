import type { T3Snapshot } from './t3Mobile';

const RUNNING = new Set(['inProgress', 'running']);

/** Whether a desktop chat is mid-turn: a tool is running, or the last word is the reader's and no reply has landed. */
export function t3Working(snapshot: T3Snapshot): boolean {
  if ((snapshot.turnItems ?? []).some((item) => item.status !== undefined && RUNNING.has(item.status))) return true;
  const last = snapshot.messages[snapshot.messages.length - 1];
  return last?.role === 'user' && !(snapshot.turnItems ?? []).some((item) => item.runId === last.runId && item.type === 'assistant_message');
}
