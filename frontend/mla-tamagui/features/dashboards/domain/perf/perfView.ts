import type { JourneyReport, PerfReportDocument, TrendPoint } from '@db/perf-store';

import { chipState, mean, quantile, spreadOf, windowsOf, within, type Figure, type Period } from '../period';

/** Below this many frames a journey is too short to rank: p95 is a handful of vsync steps. */
export const MIN_FRAMES = 100;

export interface JourneyTrend {
  key: string;
  journey: string;
  platform: string;
  frames: number;
  ranked: boolean;
  runs: { runId: string; sha: string; value: number }[];
  average: number | null;
  previousAverage: number | null;
  band: { low: number; high: number } | null;
}

export function platformsOf(doc: PerfReportDocument): string[] {
  return [...new Set(doc.reports.filter((r) => r.frames !== null).map((r) => r.platform))].sort();
}

export function reportsOf(doc: PerfReportDocument, platform: string): JourneyReport[] {
  return doc.reports.filter((r) => r.platform === platform && r.frames !== null).sort((a, b) => a.journey.localeCompare(b.journey));
}

export function anchorOf(doc: PerfReportDocument): number {
  const stamps = doc.reports.flatMap((r) => [r.run.recorded_at, ...Object.values(r.trend).flatMap((points) => points.map((p) => p.recorded_at))]);
  return stamps.length === 0 ? doc.generatedAt : Math.max(...stamps);
}

const metricOf = (report: JourneyReport, name: string): TrendPoint[] => report.trend[`${report.platform}.${name}`] ?? [];

const isRanked = (report: JourneyReport): boolean => (report.frames?.frames ?? 0) >= MIN_FRAMES;

function figureOf(id: Figure['id'], label: string, unit: string, name: string, reports: JourneyReport[], period: Period, anchor: number): Figure {
  const { current, prior } = windowsOf(period, anchor);
  const now: number[] = [];
  const before: number[] = [];
  const matched: number[] = [];
  const spreads: number[] = [];
  for (const report of reports.filter(isRanked)) {
    const points = metricOf(report, name);
    const cur = points.filter((p) => within(p.recorded_at, current)).map((p) => p.value);
    const pri = points.filter((p) => within(p.recorded_at, prior)).map((p) => p.value);
    const curMean = mean(cur);
    if (curMean !== null) now.push(curMean);
    const priMean = mean(pri);
    if (priMean !== null && curMean !== null) {
      before.push(priMean);
      matched.push(curMean);
    }
    const spread = spreadOf([...cur, ...pri]);
    if (spread !== null) spreads.push(spread);
  }
  const value = mean(now);
  const priorValue = mean(before);
  const matchedValue = mean(matched);
  const deltaPct = matchedValue === null || priorValue === null || priorValue === 0 ? null : ((matchedValue - priorValue) / priorValue) * 100;
  const spreadPct = mean(spreads);
  return { id, label, unit, value, deltaPct, spreadPct, state: chipState(deltaPct, spreadPct) };
}

function runsFigure(reports: JourneyReport[], period: Period, anchor: number): Figure {
  const { current, prior } = windowsOf(period, anchor);
  const ids = (window: { from: number; to: number }) => new Set(reports.flatMap((r) => metricOf(r, 'frameP95Ms').filter((p) => within(p.recorded_at, window)).map((p) => p.run_id)));
  const now = ids(current).size;
  const before = ids(prior).size;
  const deltaPct = before === 0 ? null : ((now - before) / before) * 100;
  return { id: 'runs', label: 'Runs', unit: '', value: now, deltaPct, spreadPct: null, state: deltaPct === null ? 'none' : 'moved' };
}

export function summaryFigures(reports: JourneyReport[], period: Period, anchor: number): Figure[] {
  return [
    figureOf('p95', 'Frame p95', 'ms', 'frameP95Ms', reports, period, anchor),
    figureOf('p50', 'Frame p50', 'ms', 'frameP50Ms', reports, period, anchor),
    figureOf('jank', 'Jank', '%', 'jankyPct', reports, period, anchor),
    runsFigure(reports, period, anchor),
  ];
}

export function journeyTrends(reports: JourneyReport[], period: Period, anchor: number): JourneyTrend[] {
  const { current, prior } = windowsOf(period, anchor);
  return reports.map((report) => {
    const points = metricOf(report, 'frameP95Ms');
    const runs = points.filter((p) => within(p.recorded_at, current)).map((p) => ({ runId: p.run_id, sha: p.sha, value: p.value }));
    const values = runs.map((r) => r.value);
    const low = quantile(values, 0.25);
    const high = quantile(values, 0.75);
    return {
      key: `${report.platform}/${report.journey}`,
      journey: report.journey,
      platform: report.platform,
      frames: report.frames?.frames ?? 0,
      ranked: isRanked(report),
      runs,
      average: mean(values),
      previousAverage: mean(points.filter((p) => within(p.recorded_at, prior)).map((p) => p.value)),
      band: low === null || high === null || values.length < 3 ? null : { low, high },
    };
  });
}

/** Ranked journeys first, the slowest first; the short ones follow, listed but not ranked. */
export function rankJourneys(trends: JourneyTrend[]): { ranked: JourneyTrend[]; short: JourneyTrend[] } {
  const ranked = trends.filter((t) => t.ranked).sort((a, b) => (b.average ?? 0) - (a.average ?? 0));
  return { ranked, short: trends.filter((t) => !t.ranked).sort((a, b) => a.journey.localeCompare(b.journey)) };
}
