import { Logger } from '@lib/logging';

import { t3NeedsYou, t3Working } from './t3Activity';
import { RcaUnavailable, WorktreeMissing, type T3Conversation, type T3Snapshot } from './t3Mobile';

type ConversationSnapshot = {
  connected: boolean;
  conversation?: T3Conversation;
  snapshot?: T3Snapshot;
  offline: boolean;
  worktreeMissing: boolean;
  error: string;
};

const IDLE: ConversationSnapshot = { connected: false, offline: false, worktreeMissing: false, error: '' };
const READER_ANSWER_END = '<!-- reader-end -->';

type Attempt = {
  controller: AbortController;
  id: symbol | null;
  timer?: ReturnType<typeof setTimeout>;
  conversation?: T3Conversation;
  failures: number;
};

export type ConversationTarget = {
  open(onSnapshot: (snapshot: T3Snapshot) => void, onDisconnected: (reason: Error) => void, signal: AbortSignal): Promise<T3Conversation>;
  /** The chat is mid-turn or waits on the person; null once it is neither or closed. */
  onActivity(activity: { title: string; needsYou: boolean } | null): void;
  /** The answer to a question of the reader, by the id of the message that asked it. */
  onReaderAnswer(questionId: string, text: string): void;
};

/** One chat on the desktop: open while someone listens, and opened again with growing pauses when it drops. Without a target it stays idle. */
export function createConversationStore(target: ConversationTarget | null) {
  let state = IDLE;
  let current: Attempt | null = null;
  const listeners = new Set<() => void>();

  function deliverReaderAnswers() {
    if (!target || !state.snapshot) return;
    const { runs, messages } = state.snapshot;
    for (const message of messages) {
      if (message.role !== 'assistant' || !message.runId || !message.text.includes(READER_ANSWER_END)) continue;
      const question = runs?.find((run) => run.id === message.runId)?.userMessageId ??
        messages.find((other) => other.role === 'user' && other.runId === message.runId)?.id;
      if (question) target.onReaderAnswer(question, message.text);
    }
  }

  function publish(patch: Partial<ConversationSnapshot>) {
    const keys = Object.keys(patch) as (keyof ConversationSnapshot)[];
    if (keys.every((key) => Object.is(state[key], patch[key]))) return;
    state = { ...state, ...patch };
    for (const listener of listeners) listener();
  }

  async function open({ open: connect, onActivity }: ConversationTarget, attempt: Attempt) {
    const id = Symbol();
    attempt.id = id;
    const isCurrent = () => current === attempt && attempt.id === id;
    function disconnected(reason: Error) {
      if (!isCurrent()) return;
      attempt.id = null;
      const missing = reason instanceof WorktreeMissing;
      publish({
        connected: false,
        conversation: undefined,
        offline: reason instanceof RcaUnavailable,
        worktreeMissing: missing,
        error: reason.message,
      });
      if (missing || !target) return;
      const delay = Math.min(1000 * 2 ** attempt.failures++, 15000);
      attempt.timer = setTimeout(() => {
        attempt.conversation?.close();
        attempt.conversation = undefined;
        void open(target, attempt);
      }, delay);
    }

    try {
      const conversation = await connect((snapshot) => {
        if (!isCurrent()) return;
        attempt.failures = 0;
        publish({ snapshot, connected: true, offline: false, error: '' });
        deliverReaderAnswers();
        const needsYou = t3NeedsYou(snapshot);
        onActivity(needsYou || t3Working(snapshot) ? { title: snapshot.thread.title, needsYou } : null);
      }, disconnected, attempt.controller.signal);
      if (!isCurrent()) {
        conversation.close();
        return;
      }
      attempt.conversation = conversation;
      publish({ conversation });
    } catch (error) {
      if (!isCurrent()) return;
      Logger.withError(error).warn('coding_agent.t3.connection_failed');
      disconnected(error instanceof Error ? error : new Error('Connection failed.'));
    }
  }

  function stop() {
    const stopped = current;
    current = null;
    state = { ...state, connected: false, conversation: undefined };
    target?.onActivity(null);
    if (!stopped) return;
    clearTimeout(stopped.timer);
    stopped.controller.abort();
    stopped.conversation?.close();
  }

  function start() {
    if (!target) return;
    current = { controller: new AbortController(), id: null, failures: 0 };
    publish({ connected: false, offline: false, worktreeMissing: false, error: '', conversation: undefined });
    void open(target, current);
  }

  return {
    deliverReaderAnswers,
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
