import type { LaneSegment } from '../../ports/Charts';

/** A stretch of the time axis, in the segments' own unit (seconds). */
export interface TimeWindow {
  start: number;
  end: number;
}

/** The window that holds every segment. */
export function fullWindow(segments: readonly LaneSegment[]): TimeWindow {
  if (segments.length === 0) return { start: 0, end: 1 };
  const start = Math.min(...segments.map((s) => s.start));
  const end = Math.max(...segments.map((s) => s.end));
  return { start, end: end > start ? end : start + 1 };
}

/** `1 / factor` of the full window around `center`, kept inside the full window. */
export function zoomWindow(full: TimeWindow, factor: number, center: number): TimeWindow {
  const span = (full.end - full.start) / Math.max(1, factor);
  const start = Math.max(full.start, Math.min(full.end - span, center - span / 2));
  return { start, end: start + span };
}

/** The window moved by `delta`, kept inside the full window. */
export function panWindow(full: TimeWindow, window: TimeWindow, delta: number): TimeWindow {
  const span = window.end - window.start;
  const start = Math.max(full.start, Math.min(full.end - span, window.start + delta));
  return { start, end: start + span };
}

/** Where a segment sits in the window, in percent from the left, clipped to it; null when it lies outside. */
export function placeSegment(segment: Pick<LaneSegment, 'start' | 'end'>, window: TimeWindow): { left: number; width: number } | null {
  const span = window.end - window.start;
  const a = Math.max(segment.start, window.start);
  const b = Math.min(segment.end, window.end);
  if (b < a || span <= 0) return null;
  return { left: ((a - window.start) / span) * 100, width: ((b - a) / span) * 100 };
}

/** A thin vertical line where one segment hands over to the next in another lane, as in a sleep-stage chart. */
export interface Connector {
  x: number;
  from: number;
  to: number;
}

/** For each segment, in start order, the segment of another lane that ended nearest its start (within `tolerance` of the window) is joined to it. */
export function connectors(segments: readonly LaneSegment[], laneIndex: (lane: string) => number, window: TimeWindow, tolerance = 0.01): Connector[] {
  const span = window.end - window.start;
  const near = span * tolerance;
  const sorted = [...segments].sort((a, b) => a.start - b.start);
  const out: Connector[] = [];
  for (const s of sorted) {
    if (s.start < window.start || s.start > window.end) continue;
    let best: LaneSegment | null = null;
    for (const p of sorted) {
      if (p.lane === s.lane || Math.abs(p.end - s.start) > near) continue;
      if (!best || Math.abs(p.end - s.start) < Math.abs(best.end - s.start)) best = p;
    }
    const [from, to] = [best ? laneIndex(best.lane) : -1, laneIndex(s.lane)];
    if (best && from >= 0 && to >= 0) out.push({ x: ((s.start - window.start) / span) * 100, from, to });
  }
  return out;
}

/** The time each lane is busy inside the window (overlapping segments counted once) and its share of the window. */
export function laneTotals(lanes: readonly { key: string }[], segments: readonly LaneSegment[], window: TimeWindow): { key: string; seconds: number; pct: number }[] {
  const span = window.end - window.start;
  return lanes.map(({ key }) => {
    const parts = segments
      .filter((s) => s.lane === key)
      .map((s) => [Math.max(s.start, window.start), Math.min(s.end, window.end)] as const)
      .filter(([a, b]) => b > a)
      .sort((x, y) => x[0] - y[0]);
    let seconds = 0;
    let reach = -Infinity;
    for (const [a, b] of parts) {
      if (b <= reach) continue;
      seconds += b - Math.max(a, reach);
      reach = b;
    }
    return { key, seconds, pct: span > 0 ? (seconds / span) * 100 : 0 };
  });
}

/** Round times for the axis under the lanes: about `count` steps of 1, 2, 5, 10, 15 or 30 seconds or minutes, or whole hours. */
export function timeTicks(window: TimeWindow, count = 4): number[] {
  const span = window.end - window.start;
  const steps = [1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 900, 1800, 3600, 7200, 10800, 21600];
  const step = steps.find((s) => span / s <= count) ?? steps[steps.length - 1]!;
  const ticks: number[] = [];
  for (let t = Math.ceil(window.start / step) * step; t <= window.end; t += step) ticks.push(t);
  return ticks;
}
