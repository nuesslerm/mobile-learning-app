import { useMemo, useSyncExternalStore } from 'react';

const TICK_MS = 60_000;

function createUpdateClock() {
  let now = Date.now();
  return {
    snapshot: () => now,
    subscribe(listener: () => void) {
      const tick = () => {
        now = Date.now();
        listener();
      };
      const timer = setInterval(tick, TICK_MS);
      return () => clearInterval(timer);
    },
  };
}

export function useUpdateClock(): number {
  const clock = useMemo(() => createUpdateClock(), []);
  return useSyncExternalStore(clock.subscribe, clock.snapshot, clock.snapshot);
}
