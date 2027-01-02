import { chatTranscript } from './chatTranscript';
import type { T3Snapshot } from './t3Mobile';

const OFFERS_A_CHANGE = /\b(shall i|should i|want me to|would you like me to)\b[^.?!]*\b(change|fix)\b[^.?!]*\?\s*$/i;
const UNFINISHED = new Set(['queued', 'starting', 'running']);

/** What can be answered with one tap: only an answer that has finished and ends offering a change. */
export function quickReplies(snapshot: T3Snapshot): string[] {
  const busy = [...(snapshot.runs ?? []), ...(snapshot.turnItems ?? [])].some((entry) => UNFINISHED.has(entry.status ?? ''));
  if (busy) return [];
  const last = chatTranscript(snapshot).at(-1);
  const offer = last?.type === 'message' && last.message.role === 'assistant' && OFFERS_A_CHANGE.test(last.message.text);
  return offer ? ['Make the change', 'Show the diff'] : [];
}
