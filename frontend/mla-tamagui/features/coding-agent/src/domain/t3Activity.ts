import type { T3Snapshot } from './t3Mobile';

const RUNNING = new Set(['inProgress', 'running']);
const REQUESTS = new Set(['approval_request', 'user_input_request']);

/** Whether a desktop chat is mid-turn: a tool is running, or the last word is the reader's and no reply has landed. */
export function t3Working(snapshot: T3Snapshot): boolean {
  if ((snapshot.turnItems ?? []).some((item) => item.status !== undefined && RUNNING.has(item.status))) return true;
  const last = snapshot.messages[snapshot.messages.length - 1];
  return last?.role === 'user' && !(snapshot.turnItems ?? []).some((item) => item.runId === last.runId && item.type === 'assistant_message');
}

/** Whether a desktop chat waits on the reader: an approval or a question is open, or the latest run ended in an error. */
export function t3NeedsYou(snapshot: T3Snapshot): boolean {
  const items = snapshot.turnItems ?? [];
  if (items.some((item) => REQUESTS.has(item.type) && item.status === 'waiting')) return true;
  const last = snapshot.messages[snapshot.messages.length - 1];
  return last?.role === 'user' && items.some((item) => item.type === 'error' && item.runId === last.runId);
}
