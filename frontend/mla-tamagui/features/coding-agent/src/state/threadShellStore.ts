// The list of threads as the shell shows it. `applyShellItem` folds one item of the shell subscription into it;
// an event that touches nothing the list shows leaves it as it is.
import { Logger } from '@lib/logging';
import type {
  OrchestrationEvent,
  OrchestrationSubscribeShellItem,
  OrchestrationThreadSummary,
} from '@app/remote-chat-agent-contracts/orchestration';
import { create } from 'zustand';

type ThreadShellState = {
  threads: OrchestrationThreadSummary[];
  applyShellItem: (item: OrchestrationSubscribeShellItem) => void;
};

function compareByUpdatedAt(
  left: OrchestrationThreadSummary,
  right: OrchestrationThreadSummary,
): number {
  return (
    left.updatedAt.localeCompare(right.updatedAt) ||
    left.id.localeCompare(right.id)
  );
}

function projectEvent(
  threads: OrchestrationThreadSummary[],
  event: OrchestrationEvent,
): OrchestrationThreadSummary[] {
  switch (event.type) {
    case 'thread.created': {
      const payload = event.payload;
      const summary: OrchestrationThreadSummary = {
        id: event.threadId,
        title: payload.title,
        cwd: payload.cwd,
        modelSelection: payload.modelSelection,
        runtimeMode: payload.runtimeMode,
        interactionMode: payload.interactionMode,
        latestTurn: null,
        createdAt: payload.createdAt,
        updatedAt: payload.createdAt,
        archivedAt: null,
        deletedAt: null,
        session: null,
        ...(payload.branch !== undefined ? { branch: payload.branch } : {}),
        ...(payload.worktreePath !== undefined
          ? { worktreePath: payload.worktreePath }
          : {}),
      };
      const withoutDuplicates = threads.filter(
        (entry) => entry.id !== summary.id,
      );
      return [...withoutDuplicates, summary].sort(compareByUpdatedAt);
    }
    case 'thread.deleted': {
      return threads.map((entry) =>
        entry.id === event.threadId
          ? {
              ...entry,
              deletedAt: event.payload.deletedAt,
              updatedAt: event.payload.deletedAt,
            }
          : entry,
      );
    }
    case 'thread.archived': {
      return threads.map((entry) =>
        entry.id === event.threadId
          ? {
              ...entry,
              archivedAt: event.payload.archivedAt,
              updatedAt: event.payload.updatedAt,
            }
          : entry,
      );
    }
    case 'thread.unarchived': {
      return threads.map((entry) =>
        entry.id === event.threadId
          ? {
              ...entry,
              archivedAt: null,
              updatedAt: event.payload.updatedAt,
            }
          : entry,
      );
    }
    case 'thread.meta-updated': {
      return threads.map((entry) => {
        if (entry.id !== event.threadId) return entry;
        const payload = event.payload;
        return {
          ...entry,
          ...(payload.title !== undefined ? { title: payload.title } : {}),
          ...(payload.cwd !== undefined ? { cwd: payload.cwd } : {}),
          ...(payload.modelSelection !== undefined
            ? { modelSelection: payload.modelSelection }
            : {}),
          ...(payload.branch !== undefined ? { branch: payload.branch } : {}),
          ...(payload.worktreePath !== undefined
            ? { worktreePath: payload.worktreePath }
            : {}),
          updatedAt: payload.updatedAt,
        };
      });
    }
    case 'thread.runtime-mode-set': {
      return threads.map((entry) =>
        entry.id === event.threadId
          ? {
              ...entry,
              runtimeMode: event.payload.runtimeMode,
              updatedAt: event.payload.updatedAt,
            }
          : entry,
      );
    }
    case 'thread.interaction-mode-set': {
      return threads.map((entry) =>
        entry.id === event.threadId
          ? {
              ...entry,
              interactionMode: event.payload.interactionMode,
              updatedAt: event.payload.updatedAt,
            }
          : entry,
      );
    }
    case 'thread.turn-start-requested': {
      return threads.map((entry) =>
        entry.id === event.threadId
          ? {
              ...entry,
              ...(event.payload.modelSelection !== undefined
                ? { modelSelection: event.payload.modelSelection }
                : {}),
              runtimeMode: event.payload.runtimeMode,
              interactionMode: event.payload.interactionMode,
              updatedAt: event.createdAt,
            }
          : entry,
      );
    }
    default:
      return threads;
  }
}

export const useThreadShellStore = create<ThreadShellState>((set, get) => ({
  threads: [],
  applyShellItem: (item) => {
    switch (item.kind) {
      case 'synchronized':
        Logger.debug('coding-agent.store.thread_shell.apply_shell_item', {
          kind: 'synchronized',
        });
        return;
      case 'snapshot': {
        const count = item.snapshot.length;
        Logger.info('coding-agent.store.thread_shell.apply_shell_item', {
          kind: 'snapshot',
          count,
        });
        set({ threads: [...item.snapshot].sort(compareByUpdatedAt) });
        return;
      }
      case 'event': {
        const threads = get().threads;
        const next = projectEvent(threads, item.event);
        if (next === threads) return;
        Logger.debug('coding-agent.store.thread_shell.apply_shell_item', {
          kind: 'event',
          type: item.event.type,
        });
        set({ threads: next });
        return;
      }
    }
  },
}));
