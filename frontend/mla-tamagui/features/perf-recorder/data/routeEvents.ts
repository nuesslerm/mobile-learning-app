import type { EventTally } from '../domain/ports';
import type { TraceEvent } from '../domain/sample';

const MARKER_MS = 1;

/** A route change is a point in time: it marks where the screen under the charts changed. */
export function createRouteEvents(now: () => number = Date.now): EventTally & { record(to: string, from?: string): void } {
  let pending: TraceEvent[] = [];
  return {
    record(to, from) {
      pending.push({ t: now(), durationMs: MARKER_MS, name: `ui.route ${from ?? '(start)'} → ${to}`, error: false });
    },
    drain() {
      const drained = pending;
      pending = [];
      return drained;
    },
  };
}
