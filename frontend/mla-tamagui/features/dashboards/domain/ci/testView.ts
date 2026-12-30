import type { CiReportDocument, CiTestEntry, CiTestKindReport, CiTestPlace, CiTestRunSummary } from '@db/ci-store';

import { stepKeyOf, stepRouteId } from './stepView';
import { within, type TimeWindow } from '../timeWindow';

export type TestKind = 'flow' | 'integration' | 'e2e' | 'unit';
export const TEST_KINDS: readonly { value: TestKind; label: string }[] = [
  { value: 'flow', label: 'Flow' },
  { value: 'integration', label: 'Integration' },
  { value: 'e2e', label: 'E2E' },
  { value: 'unit', label: 'Unit' },
];

export type TestSort = 'time' | 'failures';

/** What the Tests tab shows: a kind, a run of it and optionally one CI job of that run. */
export interface TestFilter {
  kind: TestKind;
  runId: string | null;
  job: string | null;
}

export const testRouteId = stepRouteId;
export const testKeyOf = stepKeyOf;

export function isTestKind(value: string | undefined | null): value is TestKind {
  return TEST_KINDS.some((k) => k.value === value);
}

export function kindReport(doc: CiReportDocument, kind: TestKind): CiTestKindReport | null {
  return doc.tests?.kinds.find((k) => k.kind === kind) ?? null;
}

/** The kind's runs in the window, newest first; the kind keeps its own newest runs, which may be fewer than the CI tab's. */
export function testRunsIn(report: CiTestKindReport, window: TimeWindow): CiTestRunSummary[] {
  return report.runs.filter((r) => r.ts > 0 && within(r.ts, window));
}

/** The run a filter names when the kind has it, else the newest of the window. */
export function pickedRun(runs: readonly CiTestRunSummary[], runId: string | null): CiTestRunSummary | null {
  return runs.find((r) => r.runId === runId) ?? runs[0] ?? null;
}

export interface TestRow {
  entry: CiTestEntry;
  /** Its time and outcome in the picked run; null when that run recorded no row for it. */
  ms: number | null;
  failed: boolean;
  /** Runs of the kept ones it failed in. */
  failures: number;
}

function runIndex(report: CiTestKindReport, runId: string): number {
  return report.runs.findIndex((r) => r.runId === runId);
}

/** The places of a run's units in one CI job; every place when no job is named. */
export function placesIn(run: CiTestRunSummary, job: string | null): CiTestPlace[] {
  const places = job === null ? run.places : run.places.filter((p) => p.job === job);
  return [...places].sort((a, b) => a.job.localeCompare(b.job) || (a.stepNo ?? 0) - (b.stepNo ?? 0));
}

/** The tests the picked run recorded (in the job when one is named), matching the search, by time or by failures. */
export function testRows(report: CiTestKindReport, run: CiTestRunSummary, job: string | null, sort: TestSort, query: string): TestRow[] {
  const i = runIndex(report, run.runId);
  const units = new Set(placesIn(run, job).map((p) => p.unit));
  const needle = query.trim().toLowerCase();
  const rows = report.tests
    .filter((t) => (t.ms[i] ?? null) !== null && (job === null || units.has(t.unit)))
    .filter((t) => needle.length === 0 || t.key.toLowerCase().includes(needle))
    .map((entry) => ({ entry, ms: entry.ms[i] ?? null, failed: entry.outcomes[i] === 'f', failures: [...entry.outcomes].filter((o) => o === 'f').length }));
  return rows.sort((a, b) =>
    sort === 'failures'
      ? Number(b.failed) - Number(a.failed) || b.failures - a.failures || (b.ms ?? 0) - (a.ms ?? 0)
      : (b.ms ?? 0) - (a.ms ?? 0) || a.entry.key.localeCompare(b.entry.key),
  );
}

/** Counts of the run, of one job when named. */
export function countsOf(run: CiTestRunSummary, job: string | null): { passed: number; failed: number; skipped: number } {
  if (job === null) return { passed: run.passed, failed: run.failed, skipped: run.skipped };
  const j = run.jobs.find((x) => x.job === job);
  return { passed: j?.passed ?? 0, failed: j?.failed ?? 0, skipped: j?.skipped ?? 0 };
}

export function countLabel(c: { passed: number; failed: number; skipped: number }): string {
  return [`${c.passed} passed`, c.failed > 0 ? `${c.failed} failed` : null, c.skipped > 0 ? `${c.skipped} skipped` : null].filter(Boolean).join(' · ');
}

/** Per CI job of a run, its tests of every kind: the chip a run page shows beside the job. */
export function jobTestCounts(doc: CiReportDocument, runId: string): Map<string, { passed: number; failed: number; skipped: number; kind: TestKind }> {
  const out = new Map<string, { passed: number; failed: number; skipped: number; kind: TestKind }>();
  for (const report of doc.tests?.kinds ?? []) {
    if (!isTestKind(report.kind)) continue;
    for (const j of report.runs.find((r) => r.runId === runId)?.jobs ?? []) {
      const c = out.get(j.job) ?? { passed: 0, failed: 0, skipped: 0, kind: report.kind };
      out.set(j.job, { passed: c.passed + j.passed, failed: c.failed + j.failed, skipped: c.skipped + j.skipped, kind: c.kind });
    }
  }
  return out;
}

export interface FailingTest {
  kind: TestKind;
  entry: CiTestEntry;
  place: CiTestPlace | null;
}

/** The tests that failed in a run, of every kind, with the job and step that ran them. */
export function failingTestsOf(doc: CiReportDocument, runId: string): FailingTest[] {
  return (doc.tests?.kinds ?? []).flatMap((report) => {
    const i = runIndex(report, runId);
    if (i < 0 || !isTestKind(report.kind)) return [];
    const run = report.runs[i]!;
    const kind = report.kind;
    return report.tests.filter((t) => t.outcomes[i] === 'f').map((entry) => ({ kind, entry, place: run.places.find((p) => p.unit === entry.unit && p.stage === entry.stage) ?? null }));
  });
}

/** The kind and run that hold tests in a CI step: the Tests tab filtered to them. */
export function testsOfStep(doc: CiReportDocument, runId: string, job: string, stepNo: number): { kind: TestKind; count: number } | null {
  for (const report of doc.tests?.kinds ?? []) {
    const run = report.runs.find((r) => r.runId === runId);
    const places = run?.places.filter((p) => p.job === job && p.stepNo === stepNo) ?? [];
    if (run && places.length > 0 && isTestKind(report.kind)) {
      const i = runIndex(report, runId);
      const units = new Set(places.map((p) => p.unit));
      return { kind: report.kind, count: report.tests.filter((t) => units.has(t.unit) && t.ms[i] !== null).length };
    }
  }
  return null;
}

/** The newest run that held a step's tests: the Tests tab a step page opens. */
export function newestTestRunOfStep(doc: CiReportDocument, job: string, step: string): { kind: TestKind; runId: string } | null {
  for (const report of doc.tests?.kinds ?? []) {
    if (!isTestKind(report.kind)) continue;
    const run = report.runs.find((r) => r.places.some((p) => p.job === job && p.step === step));
    if (run) return { kind: report.kind, runId: run.runId };
  }
  return null;
}

export function testsHref(filter: { kind: TestKind; runId?: string | null; job?: string | null }): string {
  const q = [`kind=${filter.kind}`, filter.runId ? `run=${encodeURIComponent(filter.runId)}` : null, filter.job ? `job=${encodeURIComponent(filter.job)}` : null].filter(Boolean).join('&');
  return `/dashboards/tests?${q}`;
}

/** The steps of a CI run with one job opened and one of its steps picked: where a test ran. */
export function runHref(runId: string, place?: { job: string; stepNo: number | null } | null): string {
  if (!place) return `/dashboards/ci/steps/${runId}`;
  const q = [`job=${encodeURIComponent(place.job)}`, place.stepNo === null ? null : `step=${place.stepNo}`].filter(Boolean).join('&');
  return `/dashboards/ci/steps/${runId}?${q}`;
}

export interface TestPage {
  kind: TestKind;
  report: CiTestKindReport;
  entry: CiTestEntry;
  /** Runs that recorded the test, newest first, with its time and where it ran. */
  runs: { run: CiTestRunSummary; ms: number; failed: boolean; place: CiTestPlace | null }[];
}

export function testPageOf(doc: CiReportDocument, key: string): TestPage | null {
  for (const report of doc.tests?.kinds ?? []) {
    const entry = report.tests.find((t) => t.key === key);
    if (!entry || !isTestKind(report.kind)) continue;
    const runs = report.runs.flatMap((run, i) => {
      const ms = entry.ms[i];
      if (ms === null || ms === undefined) return [];
      return [{ run, ms, failed: entry.outcomes[i] === 'f', place: run.places.find((p) => p.unit === entry.unit && p.stage === entry.stage) ?? null }];
    });
    return { kind: report.kind, report, entry, runs };
  }
  return null;
}

/** A test's steps as lanes on its own clock, a failed step in red. */
export function testStepTrace(entry: CiTestEntry): { lanes: { key: string; label: string; color: 'accent' | 'destructive' }[]; segments: { key: string; lane: string; start: number; end: number; label: string }[] } {
  const steps = entry.steps ?? [];
  return {
    lanes: steps.map((s, i) => ({ key: `${i}`, label: s.name, color: s.outcome === 'ok' ? 'accent' : 'destructive' })),
    segments: steps.map((s, i) => ({ key: `${i}`, lane: `${i}`, start: s.t0Ms / 1000, end: (s.t0Ms + Math.max(s.ms, 1)) / 1000, label: s.name })),
  };
}

export function formatMs(ms: number): string {
  if (ms < 1000) return `${ms}ms`;
  const s = ms / 1000;
  if (s < 60) return `${s < 10 ? s.toFixed(1) : Math.round(s)}s`;
  const m = Math.floor(s / 60);
  return m < 60 ? `${m}m ${String(Math.round(s % 60)).padStart(2, '0')}s` : `${Math.floor(m / 60)}h ${String(m % 60).padStart(2, '0')}m`;
}
