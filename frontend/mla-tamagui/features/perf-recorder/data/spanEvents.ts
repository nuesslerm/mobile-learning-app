import type { EventTally } from '../domain/ports';
import type { TraceEvent } from '../domain/sample';

export interface EndedSpan {
  name: string;
  startUnixNano: string;
  endUnixNano: string;
  error: boolean;
  attributes: Record<string, string | number | boolean>;
}

const MAX_PER_DRAIN = 100;
const NANOS_PER_MS = 1_000_000;

/** Collects the app's finished spans as trace events; calls to the perf stream itself are left out. */
export function createSpanEvents(subscribe: (listener: (span: EndedSpan) => void) => () => void, isOwnTraffic: (span: EndedSpan) => boolean): EventTally {
  let pending: TraceEvent[] = [];
  subscribe((span) => {
    if (isOwnTraffic(span) || pending.length >= MAX_PER_DRAIN) return;
    const start = Number(BigInt(span.startUnixNano) / BigInt(NANOS_PER_MS));
    const end = Number(BigInt(span.endUnixNano) / BigInt(NANOS_PER_MS));
    pending.push({ t: start, durationMs: Math.max(0, end - start), name: span.name, error: span.error });
  });
  return {
    drain() {
      const drained = pending;
      pending = [];
      return drained;
    },
  };
}
