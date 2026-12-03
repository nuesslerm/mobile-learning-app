import { Logger } from '@lib/logging';
import { useMemo, useSyncExternalStore } from 'react';

import type { BlockEditor } from '../../domain/blocks/blockEditor';
import type { BlockModel } from '../../domain/blocks/blockModel';
import { createRefresher, type Refresher } from '../../domain/blocks/latestWins';
import { readBlockModel, type BlockRead } from '../../domain/blocks/readBlockModel';

export type BlockModelStatus = 'waiting' | 'ready' | 'unavailable' | 'unsupported' | 'failed';

export type BlockModelState = {
  readonly status: BlockModelStatus;
  readonly model: BlockModel | null;
};

export type UseBlockModel = BlockModelState & {
  getModel: () => BlockModel | null;
  /** reads the editor again, after the one in flight if there is one */
  refresh: () => void;
  /** keeps the model as it is, whatever the editor does, until `release`: a drag in flight must not see its rows change under it */
  hold: () => void;
  /** lets the newest model read while held through */
  release: () => void;
};

const WAITING: BlockModelState = { status: 'waiting', model: null };

/** A read that gave no model leaves the one on show; where there is none, it says why. */
function next(previous: BlockModelState, read: BlockRead): BlockModelState {
  switch (read.kind) {
    case 'ready':
      return { status: 'ready', model: read.model };
    case 'unavailable':
      return { status: 'unavailable', model: null };
    case 'unsupported':
      return { status: 'unsupported', model: null };
    case 'not-ready':
      return previous.model ? previous : WAITING;
    case 'stale':
    case 'failed':
      return previous.model ? previous : { status: 'failed', model: null };
  }
}

function createBlockModelStore(editor: BlockEditor | null) {
  let snapshot = WAITING;
  let held = false;
  let pending: BlockRead | null = null;
  let refresher: Refresher | null = null;
  let disconnect: (() => void) | undefined;
  const listeners = new Set<() => void>();

  function publish(read: BlockRead) {
    const updated = next(snapshot, read);
    if (updated === snapshot) return;
    snapshot = updated;
    for (const listener of listeners) listener();
  }

  return {
    subscribe(listener: () => void) {
      if (!editor) return () => undefined;
      listeners.add(listener);
      if (!refresher) {
        const active = createRefresher(
          async () => {
            await editor.settled();
            const started = Date.now();
            const read = await readBlockModel(editor.client);
            Logger.info('leetcode.blocks.read', {
              kind: read.kind,
              ms: Date.now() - started,
              ...(read.kind === 'ready' ? { rows: read.model.rows.length, revision: read.model.revision, complete: read.model.complete } : {}),
            });
            return read;
          },
          (read) => {
            if (held) pending = read;
            else publish(read);
          },
        );
        refresher = active;
        const offChanged = editor.client.on('changed', active.request);
        const offReady = editor.client.on('ready', active.request);
        disconnect = () => {
          offChanged();
          offReady();
          active.stop();
        };
        active.request();
      }
      return () => {
        listeners.delete(listener);
        if (listeners.size !== 0) return;
        disconnect?.();
        disconnect = undefined;
        refresher = null;
        pending = null;
        held = false;
      };
    },
    getSnapshot: () => snapshot,
    getModel: () => snapshot.model,
    refresh: () => refresher?.request(),
    hold: () => { held = true; },
    release: () => {
      held = false;
      const read = pending;
      pending = null;
      if (read) publish(read);
    },
  };
}

const getServerSnapshot = () => WAITING;

/** Reads the live editor and holds updates while the user is dragging. */
export function useBlockModel(editor: BlockEditor | null): UseBlockModel {
  const store = useMemo(() => createBlockModelStore(editor), [editor]);
  const state = useSyncExternalStore(store.subscribe, store.getSnapshot, getServerSnapshot);
  return { ...state, getModel: store.getModel, refresh: store.refresh, hold: store.hold, release: store.release };
}
