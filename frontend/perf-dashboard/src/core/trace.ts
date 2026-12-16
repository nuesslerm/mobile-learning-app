import { WINDOW } from "./series";
import type { TraceEvent } from "./types";

const SLOT_MS = 1000;
const KEEP = 3000;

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

export type Kind = "request" | "screen" | "commit" | "stall";
export const KINDS: { kind: Kind; label: string }[] = [
  { kind: "request", label: "Requests" },
  { kind: "screen", label: "Screens" },
  { kind: "commit", label: "React commits" },
  { kind: "stall", label: "JS stalls" },
];

export function kindOf(name: string): Kind {
  if (name.startsWith("react.commit")) return "commit";
  if (name.startsWith("js.stall")) return "stall";
  if (name.startsWith("ui.")) return "screen";
  return "request";
}

/** The events that overlap the one-second slot of a sample at the given index. */
export function eventsInSecond(events: TraceEvent[], times: number[], index: number): TraceEvent[] {
  const end = times[index];
  if (end === undefined) return [];
  return events.filter((e) => e.t < end && e.t + e.durationMs >= end - SLOT_MS);
}
