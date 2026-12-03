import { useCallback, useSyncExternalStore } from 'react';

const MAX_DELAY = 2_147_483_647;
let ticked = 0;
const listeners = new Set<() => void>();
const lastTick = () => ticked;

/** The time of the last wake-up, which arrives once `wakeAt` has passed; 0 before the first one. */
export function useDueClock(wakeAt?: number) {
  const subscribe = useCallback((notify: () => void) => {
    listeners.add(notify);
    let timer: ReturnType<typeof setTimeout> | undefined;
    const arm = (due: number) => {
      timer = setTimeout(() => {
        if (Date.now() < due) { arm(due); return; }
        ticked = Date.now();
        for (const listener of listeners) listener();
      }, Math.min(MAX_DELAY, Math.max(1, due - Date.now())));
    };
    if (wakeAt !== undefined) arm(wakeAt);
    return () => {
      listeners.delete(notify);
      clearTimeout(timer);
    };
  }, [wakeAt]);
  return useSyncExternalStore(subscribe, lastTick, lastTick);
}
