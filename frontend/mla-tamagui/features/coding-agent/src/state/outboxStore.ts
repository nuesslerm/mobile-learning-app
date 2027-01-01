// features/coding-agent/src/state/outboxStore.ts
//
// Zustand store for the offline-first command queue. The data shape and
// the pure ops (`enqueue`/`remove`/`markAttempt`/`nextDue`) live in
// `src/domain/outbox.ts` so they can be unit tested
// without IO; this module wraps them, holds the cached list, and
// re-persists after every mutation through `saveOutbox`. Persistence
// is fire-and-forget after a set: the in-memory cache is the source of
// truth for the drain (in `useOutboxDrain`) and the AsyncStorage write
// is a durability backstop — a crash between two writes can drop at
// most the last command, which `nextDue` would re-issue on its next
// retry window anyway. Failures log `coding-agent.outbox.persist_failed`
// rather than throwing, so a corrupt storage row doesn't take down the
// `enqueue` call site.
import { Logger } from '@lib/logging';
import { tracedPort } from '@lib/tracing';
import AsyncStorage from '@react-native-async-storage/async-storage';
import {
  enqueue as enqueuePure,
  markAttempt as markAttemptPure,
  remove as removePure,
  OutboxItemSchema,
  type OutboxItem,
} from '../domain';
import { create } from 'zustand';

const CODING_AGENT_OUTBOX_STORAGE_KEY = 'coding-agent.outbox';

type OutboxStorage = {
  getItem(key: string): Promise<string | null>;
  setItem(key: string, value: string): Promise<void>;
};

type OutboxStorageOptions = {
  storage?: OutboxStorage;
};

const defaultStorage: OutboxStorage = tracedPort(AsyncStorage, 'outbox');

function isOutboxItem(value: unknown): value is OutboxItem {
  return OutboxItemSchema.safeParse(value).success;
}

async function loadOutbox(
  options: OutboxStorageOptions = {},
): Promise<OutboxItem[]> {
  const storage = options.storage ?? defaultStorage;
  let raw: string | null;
  try {
    raw = await storage.getItem(CODING_AGENT_OUTBOX_STORAGE_KEY);
  } catch (cause) {
    Logger.withError(cause).withMetadata({
      key: CODING_AGENT_OUTBOX_STORAGE_KEY,
    }).warn('coding-agent.outbox.load_failed');
    return [];
  }
  if (raw === null || raw.length === 0) return [];
  let parsed: unknown;
  try {
    parsed = JSON.parse(raw);
  } catch (cause) {
    Logger.withError(cause).withMetadata({
      key: CODING_AGENT_OUTBOX_STORAGE_KEY,
    }).warn('coding-agent.outbox.parse_failed');
    return [];
  }
  if (!Array.isArray(parsed)) {
    Logger.withMetadata({
      key: CODING_AGENT_OUTBOX_STORAGE_KEY,
    }).warn('coding-agent.outbox.parse_failed');
    return [];
  }
  const items: OutboxItem[] = [];
  for (const entry of parsed) {
    if (isOutboxItem(entry)) {
      items.push(entry);
    }
  }
  warnDropped('load', parsed.length, items.length);
  return items;
}

function warnDropped(
  phase: 'load' | 'save',
  total: number,
  kept: number,
): void {
  if (kept === total) return;
  Logger.warn('coding-agent.outbox.items_dropped', {
    phase,
    dropped: total - kept,
    kept,
  });
}

async function saveOutbox(
  items: readonly OutboxItem[],
  options: OutboxStorageOptions = {},
): Promise<void> {
  const storage = options.storage ?? defaultStorage;
  const validated: OutboxItem[] = [];
  for (const entry of items) {
    if (isOutboxItem(entry)) {
      validated.push(entry);
    }
  }
  warnDropped('save', items.length, validated.length);
  try {
    await storage.setItem(
      CODING_AGENT_OUTBOX_STORAGE_KEY,
      JSON.stringify(validated),
    );
  } catch (cause) {
    Logger.withError(cause).withMetadata({
      key: CODING_AGENT_OUTBOX_STORAGE_KEY,
    }).warn('coding-agent.outbox.save_failed');
  }
}

type OutboxStoreState = {
  items: OutboxItem[];
  hydrated: boolean;
  enqueue: (item: OutboxItem, options?: OutboxStorageOptions) => void;
  remove: (id: string, options?: OutboxStorageOptions) => void;
  markAttempt: (id: string, options?: OutboxStorageOptions) => void;
  hydrate: (options?: OutboxStorageOptions) => Promise<void>;
  persist: (options?: OutboxStorageOptions) => Promise<void>;
};

export const useOutboxStore = create<OutboxStoreState>((set, get) => ({
  items: [],
  hydrated: false,
  enqueue: (item, options) => {
    set((state) => ({ items: enqueuePure(state.items, item) }));
    Logger.info('coding-agent.store.outbox.enqueue', {
      id: item.id,
      threadId: item.threadId,
    });
    void get().persist(options);
  },
  remove: (id, options) => {
    let removed = false;
    set((state) => {
      if (!state.items.some((entry) => entry.id === id)) return state;
      removed = true;
      return { items: removePure(state.items, id) };
    });
    if (removed) {
      Logger.info('coding-agent.store.outbox.remove', { id });
      void get().persist(options);
    }
  },
  markAttempt: (id, options) => {
    set((state) => ({ items: markAttemptPure(state.items, id) }));
    Logger.debug('coding-agent.store.outbox.mark_attempt', { id });
    void get().persist(options);
  },
  hydrate: async (options) => {
    const items = await loadOutbox(options ?? {});
    set({ items, hydrated: true });
    Logger.info('coding-agent.store.outbox.hydrate', { count: items.length });
  },
  persist: async (options) => {
    try {
      await saveOutbox(get().items, options ?? {});
    } catch (cause) {
      Logger.withError(cause).warn(
        'coding-agent.store.outbox.persist_failed',
      );
    }
  },
}));