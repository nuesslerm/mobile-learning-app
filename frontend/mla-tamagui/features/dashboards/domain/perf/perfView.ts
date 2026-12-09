import type { JourneyReport, PerfReportDocument, TrendPoint } from '@db/perf-store';

import { chipState, mean, quantile, spreadOf, type Figure } from '../figures';
import { priorOf, within, type TimeWindow } from '../timeWindow';

/** Below this many frames a journey is too short to rank: p95 is a handful of vsync steps. */
export const MIN_FRAMES = 100;

export type Percentile = 'p50' | 'p95' | 'p99';
export type MetricId = 'frame' | 'jank' | 'memory' | 'js';

export interface Threshold {
  value: number;
  label: string;
}

export interface MetricDef {
  id: MetricId;
  label: string;
  unit: string;
  digits: number;
  /** The trend series per percentile, or the one series of a metric without percentiles. */
  series: Partial<Record<Percentile, string>> | string | null;
  /** Divides the stored value, as bytes into MB. */
  scale: number;
  thresholds: Threshold[];
  /** Why there is nothing to draw, for a metric no run records. */
  missing?: string;
}

export const METRICS: readonly MetricDef[] = [
  {
    id: 'frame',
    label: 'Frame time',
    unit: 'ms',
    digits: 1,
    series: { p50: 'frameP50Ms', p95: 'frameP95Ms', p99: 'frameP99Ms' },
    scale: 1,
    thresholds: [{ value: 16.7, label: '1 frame at 60 Hz' }, { value: 33.3, label: '2 frames' }],
  },
  { id: 'jank', label: 'Janky frames', unit: '%', digits: 1, series: 'jankyPct', scale: 1, thresholds: [] },
  { id: 'memory', label: 'Memory growth', unit: 'MB', digits: 1, series: 'loopGrowthBytes', scale: 1024 * 1024, thresholds: [] },
  { id: 'js', label: 'JS thread time', unit: 'ms', digits: 1, series: null, scale: 1, thresholds: [], missing: 'Not recorded: no run writes a JS thread metric yet.' },
];

export const DEFAULT_PERCENTILE: Percentile = 'p95';

export function metricOf(id: MetricId): MetricDef {
  return METRICS.find((m) => m.id === id) ?? METRICS[0]!;
}

export function platformsOf(doc: PerfReportDocument): string[] {
  return [...new Set(doc.reports.filter((r) => r.frames !== null).map((r) => r.platform))].sort();
}

export function reportsOf(doc: PerfReportDocument, platform: string): JourneyReport[] {
  return doc.reports.filter((r) => r.platform === platform && r.frames !== null).sort((a, b) => a.journey.localeCompare(b.journey));
}

export const isRanked = (report: JourneyReport): boolean => (report.frames?.frames ?? 0) >= MIN_FRAMES;

const pointsOf = (report: JourneyReport, name: string): TrendPoint[] => report.trend[`${report.platform}.${name}`] ?? [];

/** Every recorded point of the platform's journeys: what the time-window strip spans. */
export function pointStamps(reports: readonly JourneyReport[]): number[] {
  return [...new Set(reports.flatMap((r) => pointsOf(r, 'frameP95Ms').map((p) => p.recorded_at)))];
}

/** The percentiles of a metric the report holds a series for. */
export function percentilesOf(metric: MetricDef, reports: readonly JourneyReport[]): Percentile[] {
  if (metric.series === null || typeof metric.series === 'string') return [];
  const names = metric.series;
  return (['p50', 'p95', 'p99'] as const).filter((p) => names[p] !== undefined && reports.some((r) => pointsOf(r, names[p]!).length > 0));
}

function seriesName(metric: MetricDef, percentile: Percentile): string | null {
  if (metric.series === null || typeof metric.series === 'string') return metric.series;
  return metric.series[percentile] ?? metric.series.p95 ?? null;
}

export interface SeriesPoint {
  runId: string;
  t: number;
  v: number;
}

/** One journey's series, or with `null` the mean of the ranked journeys per run. */
export function seriesOf(reports: readonly JourneyReport[], metric: MetricDef, percentile: Percentile, journey: string | null): SeriesPoint[] {
  const name = seriesName(metric, percentile);
  if (name === null) return [];
  const chosen = journey === null ? reports.filter(isRanked) : reports.filter((r) => r.journey === journey);
  const byRun = new Map<string, { t: number; values: number[] }>();
  for (const point of chosen.flatMap((r) => pointsOf(r, name))) {
    const entry = byRun.get(point.run_id) ?? { t: point.recorded_at, values: [] };
    entry.t = Math.max(entry.t, point.recorded_at);
    entry.values.push(point.value / metric.scale);
    byRun.set(point.run_id, entry);
  }
  return [...byRun.entries()].map(([runId, e]) => ({ runId, t: e.t, v: mean(e.values) ?? 0 })).sort((a, b) => a.t - b.t);
}

export interface Tile extends Figure {
  spark: number[];
  missing: string | null;
}

/** A tile per metric: the mean in the window, its change against the window before it, and the window's points as a sparkline. */
export function railTiles(reports: readonly JourneyReport[], window: TimeWindow): Tile[] {
  const prior = priorOf(window);
  return METRICS.map((metric) => {
    const series = seriesOf(reports, metric, DEFAULT_PERCENTILE, null);
    const now = series.filter((p) => within(p.t, window)).map((p) => p.v);
    const before = series.filter((p) => within(p.t, prior)).map((p) => p.v);
    const value = mean(now);
    const priorValue = mean(before);
    const deltaPct = value === null || priorValue === null || priorValue === 0 ? null : ((value - priorValue) / priorValue) * 100;
    const spreadPct = spreadOf([...now, ...before]);
    const label = typeof metric.series === 'object' && metric.series !== null ? `${metric.label} p95` : metric.label;
    return { id: metric.id, label, unit: metric.unit, value, deltaPct, spreadPct, state: chipState(deltaPct, spreadPct), spark: now, missing: metric.missing ?? null };
  });
}

export interface ChartModel {
  points: (SeriesPoint & { leftPct: number; bottomPct: number })[];
  top: number;
  thresholds: (Threshold & { bottomPct: number })[];
  latest: number | null;
  typical: { low: number; high: number } | null;
}

/** The window's points on a shared scale from zero, with the thresholds on the same scale. */
export function chartOf(series: readonly SeriesPoint[], window: TimeWindow, thresholds: readonly Threshold[]): ChartModel {
  const inWindow = series.filter((p) => within(p.t, window));
  const values = inWindow.map((p) => p.v);
  const top = Math.max(1e-9, ...values, ...thresholds.map((t) => t.value)) * 1.15;
  const first = inWindow[0]?.t ?? 0;
  const span = (inWindow[inWindow.length - 1]?.t ?? 0) - first;
  const low = quantile(values, 0.25);
  const high = quantile(values, 0.75);
  return {
    points: inWindow.map((p, i) => ({ ...p, leftPct: span === 0 ? (inWindow.length === 1 ? 50 : (i / Math.max(1, inWindow.length - 1)) * 100) : ((p.t - first) / span) * 100, bottomPct: (p.v / top) * 100 })),
    top,
    thresholds: thresholds.map((t) => ({ ...t, bottomPct: (t.value / top) * 100 })),
    latest: values[values.length - 1] ?? null,
    typical: low === null || high === null || values.length < 3 ? null : { low, high },
  };
}

export interface JourneyRow {
  journey: string;
  frames: number;
  ranked: boolean;
  value: number | null;
  runs: number;
}

/** Ranked journeys first, the slowest first; the short ones follow, listed but not ranked. */
export function journeyRows(reports: readonly JourneyReport[], metric: MetricDef, percentile: Percentile, window: TimeWindow): JourneyRow[] {
  const rows = reports.map((r) => {
    const values = seriesOf([r], metric, percentile, r.journey).filter((p) => within(p.t, window)).map((p) => p.v);
    return { journey: r.journey, frames: r.frames?.frames ?? 0, ranked: isRanked(r), value: mean(values), runs: values.length };
  });
  return [
    ...rows.filter((r) => r.ranked).sort((a, b) => (b.value ?? -1) - (a.value ?? -1) || a.journey.localeCompare(b.journey)),
    ...rows.filter((r) => !r.ranked).sort((a, b) => a.journey.localeCompare(b.journey)),
  ];
}
