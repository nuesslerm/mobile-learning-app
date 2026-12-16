import type { EventTally } from '../domain/ports';
import type { TraceEvent } from '../domain/sample';

const STALL_MS = 50;

/** A gap between two animation frames longer than 50 ms is a stretch where the JS thread did not get to run: an event of its own. */
export function createFrameStalls(now: () => number = Date.now, raf: (run: () => void) => unknown = requestAnimationFrame): EventTally {
  let pending: TraceEvent[] = [];
  let last = now();
  const loop = () => {
    const at = now();
    if (at - last > STALL_MS && pending.length < 200) pending.push({ t: last, durationMs: at - last, name: 'js.stall', error: at - last > 200 });
    last = at;
    raf(loop);
  };
  raf(loop);
  return {
    drain() {
      const drained = pending;
      pending = [];
      return drained;
    },
  };
}
