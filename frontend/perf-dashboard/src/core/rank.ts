import type { TraceEvent } from "./types";

export interface Ranked {
  name: string;
  count: number;
  totalMs: number;
  maxMs: number;
}

/** A commit event's name carries its counts; the group is the part before the first " ×". */
export const groupName = (name: string): string => name.split(" ×")[0]!;

export function group(events: TraceEvent[]): Ranked[] {
  const by = new Map<string, Ranked>();
  for (const e of events) {
    const key = groupName(e.name);
    const r = by.get(key) ?? { name: key, count: 0, totalMs: 0, maxMs: 0 };
    r.count += 1;
    r.totalMs += e.durationMs;
    r.maxMs = Math.max(r.maxMs, e.durationMs);
    by.set(key, r);
  }
  return [...by.values()];
}

export const slowest = (events: TraceEvent[], n = 5): Ranked[] => group(events).sort((a, b) => b.maxMs - a.maxMs).slice(0, n);
export const mostRepeated = (events: TraceEvent[], n = 5): Ranked[] => group(events).sort((a, b) => b.count - a.count).slice(0, n);
