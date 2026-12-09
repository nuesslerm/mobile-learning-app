export type Period = 'W' | 'M' | '6M';

export const PERIODS: readonly { value: Period; label: string; days: number }[] = [
  { value: 'W', label: 'W', days: 7 },
  { value: 'M', label: 'M', days: 30 },
  { value: '6M', label: '6M', days: 180 },
];

const DAY_S = 86_400;

export interface PeriodWindows {
  current: { from: number; to: number };
  prior: { from: number; to: number };
}

/** The period ends at the newest record, not at the clock, so a stale report still shows its latest week. */
export function windowsOf(period: Period, anchor: number): PeriodWindows {
  const span = (PERIODS.find((p) => p.value === period)?.days ?? 7) * DAY_S;
  return { current: { from: anchor - span, to: anchor }, prior: { from: anchor - 2 * span, to: anchor - span } };
}

export function within(ts: number, window: { from: number; to: number }): boolean {
  return ts > window.from && ts <= window.to;
}

export function mean(values: readonly number[]): number | null {
  return values.length === 0 ? null : values.reduce((a, b) => a + b, 0) / values.length;
}

export function quantile(values: readonly number[], q: number): number | null {
  if (values.length === 0) return null;
  const sorted = [...values].sort((a, b) => a - b);
  const at = (sorted.length - 1) * q;
  const lo = Math.floor(at);
  const hi = Math.ceil(at);
  return (sorted[lo] ?? 0) + ((sorted[hi] ?? 0) - (sorted[lo] ?? 0)) * (at - lo);
}

export function formatNumber(value: number | null, digits = 1): string {
  return value === null ? '-' : value.toFixed(digits);
}

export function formatDelta(pct: number): string {
  const rounded = Math.round(pct);
  return `${rounded > 0 ? '+' : ''}${rounded === 0 ? 0 : rounded}%`;
}

export function formatDuration(seconds: number): string {
  if (seconds < 60) return `${Math.round(seconds)}s`;
  const minutes = Math.floor(seconds / 60);
  const rest = Math.round(seconds % 60);
  return minutes < 60 ? `${minutes}m ${String(rest).padStart(2, '0')}s` : `${Math.floor(minutes / 60)}h ${String(minutes % 60).padStart(2, '0')}m`;
}

export type ChipState = 'none' | 'inside-spread' | 'moved';

/** Relative interquartile range of the values, in percent of their median: the run-to-run spread. Null under 3 values. */
export function spreadOf(values: readonly number[]): number | null {
  const q1 = quantile(values, 0.25);
  const q3 = quantile(values, 0.75);
  const mid = quantile(values, 0.5);
  if (q1 === null || q3 === null || mid === null || mid === 0 || values.length < 3) return null;
  return ((q3 - q1) / mid) * 100;
}

/** A change inside the spread is noise: it stays neutral. No prior period, no chip. */
export function chipState(deltaPct: number | null, spreadPct: number | null): ChipState {
  if (deltaPct === null) return 'none';
  return spreadPct === null || Math.abs(deltaPct) <= spreadPct ? 'inside-spread' : 'moved';
}

export interface Figure {
  id: string;
  label: string;
  unit: string;
  value: number | null;
  deltaPct: number | null;
  spreadPct: number | null;
  state: ChipState;
}
