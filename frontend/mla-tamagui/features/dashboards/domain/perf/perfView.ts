import type { JourneyReport, PerfReportDocument, Regression } from './perfReportSchema';

export type VerdictTone = 'danger' | 'success' | 'neutral';

export function verdictTone(verdict: string): VerdictTone {
  if (verdict === 'regressed') return 'danger';
  if (verdict === 'improved') return 'success';
  return 'neutral';
}

export function formatDelta(pct: number): string {
  const sign = pct > 0 ? '+' : '';
  return `${sign}${pct.toFixed(1)}%`;
}

export function formatNumber(value: number | null, digits = 1): string {
  return value === null ? '-' : value.toFixed(digits);
}

export function platformsOf(doc: PerfReportDocument): string[] {
  return [...new Set(doc.reports.map((r) => r.platform))].sort();
}

export function journeysOf(doc: PerfReportDocument, platform: string): string[] {
  return doc.reports.filter((r) => r.platform === platform).map((r) => r.journey).sort();
}

export function findReport(doc: PerfReportDocument, platform: string, journey: string): JourneyReport | undefined {
  return doc.reports.find((r) => r.platform === platform && r.journey === journey);
}

export function worstFirst(regressions: readonly Regression[]): Regression[] {
  const rank = (r: Regression) => (r.verdict === 'regressed' ? 0 : r.verdict === 'improved' ? 1 : 2);
  return [...regressions].sort((a, b) => rank(a) - rank(b) || Math.abs(b.delta_pct) - Math.abs(a.delta_pct));
}
