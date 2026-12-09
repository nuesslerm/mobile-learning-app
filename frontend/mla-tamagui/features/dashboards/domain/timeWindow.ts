export const STRIP_BUCKETS = 24;

/** A stretch of the history, in seconds: `from` inclusive, `to` exclusive. */
export interface TimeWindow {
  from: number;
  to: number;
}

export interface Bucket extends TimeWindow {
  count: number;
}

/** The whole history cut into equal stretches of time, with how many records fall in each. */
export interface Strip {
  start: number;
  end: number;
  buckets: Bucket[];
}

/** The first and last bucket of the picked window, both included. */
export interface BucketRange {
  start: number;
  end: number;
}

export function stripOf(stamps: readonly number[], size = STRIP_BUCKETS): Strip {
  const valid = stamps.filter((t) => t > 0);
  if (valid.length === 0) return { start: 0, end: 0, buckets: [] };
  const start = Math.min(...valid);
  const end = Math.max(...valid);
  const n = end === start ? 1 : size;
  const width = (end + 1 - start) / n;
  const buckets: Bucket[] = Array.from({ length: n }, (_, i) => ({ from: start + i * width, to: start + (i + 1) * width, count: 0 }));
  for (const t of valid) {
    const bucket = buckets[Math.min(n - 1, Math.floor((t - start) / width))];
    if (bucket) bucket.count += 1;
  }
  return { start, end, buckets };
}

/** No pick, or one outside the strip, is the whole history. */
export function rangeOf(strip: Strip, range: BucketRange | null): BucketRange {
  const last = Math.max(0, strip.buckets.length - 1);
  if (range === null) return { start: 0, end: last };
  const start = Math.max(0, Math.min(last, range.start));
  return { start, end: Math.max(start, Math.min(last, range.end)) };
}

export function isWhole(strip: Strip, range: BucketRange | null): boolean {
  const r = rangeOf(strip, range);
  return r.start === 0 && r.end === Math.max(0, strip.buckets.length - 1);
}

export function windowOf(strip: Strip, range: BucketRange | null): TimeWindow {
  if (strip.buckets.length === 0) return { from: 0, to: Number.POSITIVE_INFINITY };
  const r = rangeOf(strip, range);
  return { from: strip.buckets[r.start]!.from, to: strip.buckets[r.end]!.to };
}

export function within(ts: number, window: TimeWindow): boolean {
  return ts >= window.from && ts < window.to;
}

/** The window of the same length right before this one: what a change is measured against. */
export function priorOf(window: TimeWindow): TimeWindow {
  return { from: window.from - (window.to - window.from), to: window.from };
}

export function countIn(strip: Strip, range: BucketRange | null): number {
  const r = rangeOf(strip, range);
  return strip.buckets.slice(r.start, r.end + 1).reduce((sum, b) => sum + b.count, 0);
}

/** Moves one edge by whole buckets; the edges never cross. */
export function moveEdge(strip: Strip, range: BucketRange | null, edge: 'start' | 'end', delta: number): BucketRange {
  const r = rangeOf(strip, range);
  const last = Math.max(0, strip.buckets.length - 1);
  if (edge === 'start') return { start: Math.max(0, Math.min(r.end, r.start + delta)), end: r.end };
  return { start: r.start, end: Math.min(last, Math.max(r.start, r.end + delta)) };
}

/** Two taps pick a window: the first marks one bucket and stays as the anchor, the second closes the window over both. */
export function tapBucket(anchor: number | null, index: number): { range: BucketRange; anchor: number | null } {
  if (anchor === null) return { range: { start: index, end: index }, anchor: index };
  return { range: { start: Math.min(anchor, index), end: Math.max(anchor, index) }, anchor: null };
}

const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
const pad = (n: number) => String(n).padStart(2, '0');

/** Day, month and time in UTC, so a label reads the same wherever it is opened. */
export function formatStamp(ts: number): string {
  const d = new Date(Math.round(ts) * 1000);
  return `${pad(d.getUTCDate())} ${MONTHS[d.getUTCMonth()]} ${pad(d.getUTCHours())}:${pad(d.getUTCMinutes())}`;
}
