import { useSyncExternalStore } from 'react';

import { subscribeReducedMotion } from './reducedMotionSource';

let reduced = false;
let stopSource: (() => void) | undefined;
const listeners = new Set<() => void>();

function subscribe(listener: () => void) {
  listeners.add(listener);
  if (listeners.size === 1) {
    stopSource = subscribeReducedMotion((next) => {
      if (reduced === next) return;
      reduced = next;
      listeners.forEach((notify) => notify());
    });
  }
  return () => {
    listeners.delete(listener);
    if (!listeners.size) {
      stopSource?.();
      stopSource = undefined;
      reduced = false;
    }
  };
}

export function useReducedMotion(): boolean {
  return useSyncExternalStore(subscribe, () => reduced, () => false);
}
