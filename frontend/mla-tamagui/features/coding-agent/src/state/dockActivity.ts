import { useSyncExternalStore } from 'react';

export type ChatActivity = { title: string; needsYou: boolean };

let activity: ReadonlyMap<string, ChatActivity> = new Map();
const listeners = new Set<() => void>();

/** The desktop chats open on this phone that are mid-turn or wait on the reader, by thread id; the pill counts them. */
export function reportChatActivity(threadId: string, next: ChatActivity | null) {
  const before = activity.get(threadId) ?? null;
  if (before?.title === next?.title && before?.needsYou === next?.needsYou) return;
  const map = new Map(activity);
  if (next === null) map.delete(threadId);
  else map.set(threadId, next);
  activity = map;
  for (const listener of listeners) listener();
}

export function useChatActivity(): ReadonlyMap<string, ChatActivity> {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    () => activity,
    () => activity,
  );
}
