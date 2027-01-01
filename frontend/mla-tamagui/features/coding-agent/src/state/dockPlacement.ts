import { Logger } from '@lib/logging';
import AsyncStorage from '@react-native-async-storage/async-storage';
import { useSyncExternalStore } from 'react';

import { DEFAULT_PLACEMENT, placementOf, type DockPlacement } from '../domain/edgeDock';

const DOCK_PLACEMENT_KEY = 'coding-agent.dock.placement';

let placement: DockPlacement = DEFAULT_PLACEMENT;
let loading: Promise<void> | null = null;
let moved = false;
const listeners = new Set<() => void>();

function publish(next: DockPlacement) {
  placement = next;
  listeners.forEach((listener) => listener());
}

function parse(raw: string): unknown {
  try {
    return JSON.parse(raw);
  } catch (cause) {
    Logger.withError(cause).warn('coding-agent.dock.placement_unreadable');
    return null;
  }
}

function load() {
  loading ??= AsyncStorage.getItem(DOCK_PLACEMENT_KEY)
    .then((raw) => {
      const saved = raw ? placementOf(parse(raw)) : null;
      if (saved && !moved) publish(saved);
    })
    .catch((cause: unknown) => Logger.withError(cause).warn('coding-agent.dock.placement_read_failed'));
  return loading;
}

/** Where the mascot rests, read once from the device; a move is kept there for the next launch. */
const dockPlacement = {
  get: () => placement,
  load,
  save(next: DockPlacement) {
    moved = true;
    publish(next);
    Logger.info('coding-agent.dock.placed', { side: next.side, at: Number(next.at.toFixed(3)) });
    AsyncStorage.setItem(DOCK_PLACEMENT_KEY, JSON.stringify(next)).catch((cause: unknown) =>
      Logger.withError(cause).warn('coding-agent.dock.placement_write_failed'),
    );
  },
  /** Forgets the in-memory placement so the next mount reads the device again, as a relaunch does. */
  reset() {
    loading = null;
    moved = false;
    publish(DEFAULT_PLACEMENT);
  },
};

const subscribe = (listener: () => void) => {
  listeners.add(listener);
  void load();
  return () => void listeners.delete(listener);
};

export const useDockPlacement = Object.assign((): DockPlacement => useSyncExternalStore(subscribe, dockPlacement.get, dockPlacement.get), dockPlacement);
