import { WINDOW } from "./series";
import type { TraceEvent } from "./types";

const SLOT_MS = 1000;
const KEEP = 600;

export interface Frame {
  startMs: number;
  endMs: number;
}

/** The chart window: the last WINDOW seconds, ending at the newest sample. A sample at T covers [T - 1 s, T). */
export function frameOf(times: number[]): Frame | null {
  if (times.length === 0) return null;
  const endMs = times[times.length - 1]!;
  return { startMs: endMs - WINDOW * SLOT_MS, endMs };
}

export function merge(events: TraceEvent[], batch: TraceEvent[]): TraceEvent[] {
  return [...events, ...batch].sort((a, b) => a.t - b.t).slice(-KEEP);
}

export const inFrame = (events: TraceEvent[], frame: Frame): TraceEvent[] => events.filter((e) => e.t + e.durationMs >= frame.startMs && e.t < frame.endMs);

/** The index into the series arrays of the second an instant falls in, or null if no sample covers it. */
export function sampleIndexAt(t: number, frame: Frame, length: number): number | null {
  const slot = Math.floor((t - frame.startMs) / SLOT_MS);
  const index = slot - (WINDOW - length);
  return index >= 0 && index < length ? index : null;
}

/** Where along the window (0 to 1) an instant sits; the waterfall and the chart slots share this axis. */
export const fractionAt = (t: number, frame: Frame): number => Math.min(1, Math.max(0, (t - frame.startMs) / (WINDOW * SLOT_MS)));
