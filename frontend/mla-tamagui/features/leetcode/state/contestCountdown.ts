import { useMemo, useSyncExternalStore } from 'react';

function createCountdown(startsAt: number) {
  const remaining = () => Math.max(0, Math.ceil((startsAt - Date.now()) / 1000));
  let seconds = remaining();
  return {
    subscribe(notify: () => void) {
      function tick() {
        const next = remaining();
        if (next === 0) clearInterval(timer);
        if (seconds === next) return;
        seconds = next;
        notify();
      }
      const timer = seconds > 0 ? setInterval(tick, 1000) : undefined;
      tick();
      return () => clearInterval(timer);
    },
    getSnapshot: () => seconds,
  };
}

export function useContestCountdown(startsAt: number): number {
  const countdown = useMemo(() => createCountdown(startsAt), [startsAt]);
  return useSyncExternalStore(countdown.subscribe, countdown.getSnapshot, countdown.getSnapshot);
}
