import type { CiScreenFigures, CiTracesReport, CiUseCaseFigures } from '@db/ci-store';

import { formatMs } from './testView';

/** A use case that talks to this many kinds of outside systems, or calls out this often per run, probably does more than one job. */
export const SPLIT_KINDS = 3;
export const SPLIT_CALLS = 10;

export type UseCaseSort = 'split' | 'own' | 'failures';

export interface UseCaseRow {
  key: string;
  name: string;
  service: string;
  calls: number;
  /** Calls out of the process per run of the use case. */
  ioPerCall: number;
  kinds: string[];
  /** Mean time per run that no call out and no inner use case accounts for. */
  ownMs: number;
  totalMs: number;
  failedPct: number;
  /** Why it is a candidate to split; null when it is none. */
  split: string | null;
}

export const servicesOf = (report: CiTracesReport): string[] => [...new Set(report.useCases.map((u) => u.service))].sort();

/** Per-run counts under ten keep one decimal, so 0.4 calls does not read as none. */
export const formatPerRun = (n: number) => (Number.isInteger(n) || n >= 10 ? String(Math.round(n)) : n.toFixed(1));

/** A mean in milliseconds keeps one decimal below ten. */
export const formatMean = (ms: number) => formatMs(ms < 10 ? Math.round(ms * 10) / 10 : Math.round(ms));

function splitReason(kinds: number, ioPerCall: number): string | null {
  const reasons = [
    ...(kinds >= SPLIT_KINDS ? [`${kinds} kinds of I/O`] : []),
    ...(ioPerCall >= SPLIT_CALLS ? [`${formatPerRun(ioPerCall)} I/O calls per run`] : []),
  ];
  return reasons.length > 0 ? reasons.join(', ') : null;
}

/** A `db.` span is a call to any port that keeps data, so the table calls it a store. */
const KIND_LABELS: Record<string, string> = { database: 'store' };

function rowOf(u: CiUseCaseFigures): UseCaseRow {
  const ioPerCall = u.io.reduce((sum, k) => sum + k.calls, 0) / Math.max(1, u.calls);
  const kinds = u.io.filter((k) => k.calls > 0).map((k) => KIND_LABELS[k.kind] ?? k.kind);
  return {
    key: `${u.service}/${u.useCase}`, name: u.useCase, service: u.service, calls: u.calls, ioPerCall, kinds,
    ownMs: u.ownMs, totalMs: u.totalMs, failedPct: (100 * u.failed) / Math.max(1, u.calls), split: splitReason(kinds.length, ioPerCall),
  };
}

const ORDER: Record<UseCaseSort, (row: UseCaseRow) => number[]> = {
  split: (r) => [r.split === null ? 0 : 1, r.kinds.length, r.ioPerCall],
  own: (r) => [r.ownMs],
  failures: (r) => [r.failedPct, r.calls],
};

/** Largest first on each figure in turn. */
function descending(a: number[], b: number[]): number {
  const at = a.findIndex((v, i) => v !== b[i]);
  return at < 0 ? 0 : b[at]! - a[at]!;
}

/** The use cases of one service, or of all, with the candidates to split on top unless another order is asked for. */
export function useCaseRows(report: CiTracesReport, service: string | null, sort: UseCaseSort): UseCaseRow[] {
  const order = ORDER[sort];
  return report.useCases
    .filter((u) => service === null || u.service === service)
    .map(rowOf)
    .sort((a, b) => descending(order(a), order(b)) || a.key.localeCompare(b.key));
}

/** The screens, the slowest to show its data first. */
export function screenRows(report: CiTracesReport): CiScreenFigures[] {
  const slowest = (s: CiScreenFigures) => [s.lcp?.p95Ms ?? -1, s.fcp?.p95Ms ?? -1];
  return [...report.screens].sort((a, b) => descending(slowest(a), slowest(b)) || a.screen.localeCompare(b.screen));
}
