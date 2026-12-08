import { useSyncExternalStore } from 'react';

let working: ReadonlyMap<string, string> = new Map();
const listeners = new Set<() => void>();

/** The desktop chats open on this phone that are mid-turn, by thread id with their title; the pill counts them. */
export function reportChatWorking(threadId: string, title: string | null) {
  if ((working.get(threadId) ?? null) === title) return;
  const next = new Map(working);
  if (title === null) next.delete(threadId);
  else next.set(threadId, title);
  working = next;
  for (const listener of listeners) listener();
}

export function useChatsWorking(): ReadonlyMap<string, string> {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    () => working,
    () => working,
  );
}
