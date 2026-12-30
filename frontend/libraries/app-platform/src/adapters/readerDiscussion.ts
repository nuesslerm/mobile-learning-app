import { useSyncExternalStore } from 'react';

type Discussion = { text: string; receive: (question: string, reply: string) => boolean };
type Ticket = { discussion: Discussion; question: string; thread: string; endpoint: string };
let pending: Discussion | undefined;
const requests = new Map<string, Ticket>();
const listeners = new Set<() => void>();
function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}
const get = () => pending;
function set(next?: Discussion) {
  pending = next;
  listeners.forEach((listener) => listener());
}
function reset() {
  requests.clear();
  set();
}
function sent(discussion: Discussion, id: string, question: string, thread: string, endpoint: string) {
  if (pending !== discussion) return;
  requests.set(id, { discussion, question, thread, endpoint });
  set();
}
function reply(endpoint: string, thread: string, id: string, body: string) {
  const ticket = requests.get(id);
  if (ticket?.thread !== thread || ticket.endpoint !== endpoint) return;
  if (ticket.discussion.receive(ticket.question, body)) requests.delete(id);
}
export const readerDiscussion = {
  get,
  set,
  reset,
  sent,
  reply,
  usePending: () => useSyncExternalStore(subscribe, get, get),
};
