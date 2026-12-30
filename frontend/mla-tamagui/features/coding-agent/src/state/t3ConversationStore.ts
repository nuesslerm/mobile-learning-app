import { readerDiscussion } from '@lib/app-platform';
import { Logger } from '@lib/logging';

import { t3NeedsYou, t3Working } from '../domain/t3Activity';
import { reportChatActivity } from './dockActivity';

import type { Pairing } from '../domain/mobile';
import {
  RcaUnavailable,
  WorktreeMissing,
  type T3Conversation,
  type T3MobilePort,
  type T3Snapshot,
} from '../domain/t3Mobile';

type ConversationSnapshot = {
  connected: boolean;
  conversation?: T3Conversation;
  snapshot?: T3Snapshot;
  offline: boolean;
  worktreeMissing: boolean;
  error: string;
};

const IDLE: ConversationSnapshot = { connected: false, offline: false, worktreeMissing: false, error: '' };
type Binding = {
  controller: AbortController;
  attempt: symbol | null;
  timer?: ReturnType<typeof setTimeout>;
  conversation?: T3Conversation;
  failures: number;
};

export function createT3ConversationStore(
  api: T3MobilePort,
  pair: Pairing | null | undefined,
  threadId?: string,
  checkoutId?: string,
) {
  let state = IDLE;
  let binding: Binding | null = null;
  const listeners = new Set<() => void>();

  function deliverReplies() {
    if (!pair || !threadId || !state.snapshot) return;
    const { runs, messages } = state.snapshot;
    for (const message of messages) {
      if (message.role !== 'assistant' || !message.runId || !message.text.includes('<!-- reader-end -->')) continue;
      const id = runs?.find(run => run.id === message.runId)?.userMessageId ??
        messages.find(m => m.role === 'user' && m.runId === message.runId)?.id;
      if (id) readerDiscussion.reply(pair.endpoint, threadId, id, message.text);
    }
  }

  function publish(patch: Partial<ConversationSnapshot>) {
    const keys = Object.keys(patch) as (keyof ConversationSnapshot)[];
    if (keys.every((key) => Object.is(state[key], patch[key]))) return;
    state = { ...state, ...patch };
    for (const listener of listeners) listener();
  }

  async function open(session: Binding) {
    if (!pair || !threadId) return;
    const attempt = Symbol();
    session.attempt = attempt;
    const isCurrent = () => binding === session && session.attempt === attempt;
    function disconnected(reason: Error) {
      if (!isCurrent()) return;
      session.attempt = null;
      const missing = reason instanceof WorktreeMissing;
      publish({
        connected: false,
        conversation: undefined,
        offline: reason instanceof RcaUnavailable,
        worktreeMissing: missing,
        error: reason.message,
      });
      if (!missing) {
        const delay = Math.min(1000 * 2 ** session.failures++, 15000);
        session.timer = setTimeout(() => {
          session.conversation?.close();
          session.conversation = undefined;
          void open(session);
        }, delay);
      }
    }

    try {
      const connection = await api.open(pair, threadId, (snapshot) => {
        if (!isCurrent()) return;
        session.failures = 0;
        publish({ snapshot, connected: true, offline: false, error: '' });
        deliverReplies();
        reportChatActivity(threadId, t3NeedsYou(snapshot) ? { title: snapshot.thread.title, needsYou: true } : t3Working(snapshot) ? { title: snapshot.thread.title, needsYou: false } : null);
      }, disconnected, checkoutId, session.controller.signal);
      if (!isCurrent()) {
        connection.close();
        return;
      }
      session.conversation = connection;
      publish({ conversation: connection });
    } catch (error) {
      if (!isCurrent()) return;
      Logger.withError(error).warn('coding_agent.t3.connection_failed');
      disconnected(error instanceof Error ? error : new Error('Connection failed.'));
    }
  }

  function stop() {
    const current = binding;
    binding = null;
    state = { ...state, connected: false, conversation: undefined };
    if (threadId) reportChatActivity(threadId, null);
    if (!current) return;
    clearTimeout(current.timer);
    current.controller.abort();
    current.conversation?.close();
  }

  function start() {
    if (!pair || !threadId) return;
    binding = { controller: new AbortController(), attempt: null, failures: 0 };
    publish({ connected: false, offline: false, worktreeMissing: false, error: '', conversation: undefined });
    void open(binding);
  }

  return {
    deliverReplies,
    snapshot: () => state,
    serverSnapshot: () => IDLE,
    subscribe(listener: () => void) {
      listeners.add(listener);
      if (listeners.size === 1) start();
      return () => {
        listeners.delete(listener);
        if (listeners.size === 0) stop();
      };
    },
    retry() {
      stop();
      if (listeners.size > 0) start();
    },
  };
}
