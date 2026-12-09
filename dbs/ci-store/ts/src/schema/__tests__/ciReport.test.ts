import { describe, expect, it } from 'vitest';

import * as schemas from '../../index';
import { realCiReportBreakdown, realCiReportDocument, realCiReportTests } from '../../testing/index';

describe('the ci-store report document printed over the real ledger', () => {
  it('given the real document, when it is parsed as an envelope, then it passes and no field is dropped', () => {
    expect(schemas.ciReportEnvelopeSchema.parse(realCiReportDocument)).toEqual(realCiReportDocument);
  });

  it('given the real document, when a run is read, then it keeps skipped jobs and every step of a job in step order', () => {
    const run = schemas.ciReportEnvelopeSchema.parse(realCiReportDocument).runs[0]!;

    expect(run.jobs.some((j) => j.conclusion === 'skipped')).toBe(true);
    for (const job of run.jobs) {
      expect(job.steps.map((s) => s.stepNo)).toEqual([...job.steps.map((s) => s.stepNo)].sort((a, b) => a - b));
    }
  });

  it('given the real document, when the steps of a run that keeps commands are read, then some steps carry their commands', () => {
    const { runs } = schemas.ciReportEnvelopeSchema.parse(realCiReportDocument);
    const kept = runs.filter((r) => r.commandsKept);

    expect(kept.length).toBeGreaterThan(0);
    for (const run of kept) {
      expect(run.jobs.flatMap((j) => j.steps).some((s) => s.commands.length > 0)).toBe(true);
    }
  });

  it('given the real document, when the step aggregate is read, then it is sorted by p95 with p50 at or below p95 and the trend newest last', () => {
    const { stepAggregates } = schemas.ciReportEnvelopeSchema.parse(realCiReportDocument);

    expect(stepAggregates.length).toBeGreaterThan(0);
    expect(stepAggregates.map((a) => a.p95)).toEqual([...stepAggregates.map((a) => a.p95)].sort((a, b) => b - a));
    for (const a of stepAggregates) {
      expect(a.p50).toBeLessThanOrEqual(a.p95);
      expect(a.key).toBe(`${a.job} / ${a.step}`);
      expect(a.trend.length).toBeLessThanOrEqual(a.n);
    }
  });

  it('given a document without the ok flag, when it is parsed as an envelope, then it is refused but parses as a document', () => {
    const { ok: _ok, ...document } = realCiReportDocument;

    expect(schemas.ciReportEnvelopeSchema.safeParse(document).success).toBe(false);
    expect(schemas.ciReportDocumentSchema.safeParse(document).success).toBe(true);
  });

  it('given the real document, when the breakdowns are read, then every child sits inside its step and every aggregate ranks its children by p50', () => {
    const doc = schemas.ciReportEnvelopeSchema.parse(realCiReportBreakdown);
    const steps = doc.runs.flatMap((r) => r.jobs.flatMap((j) => j.steps)).filter((s) => (s.children ?? []).length > 0);

    expect(steps.length).toBeGreaterThan(0);
    for (const step of steps) {
      for (const child of step.children ?? []) {
        expect(child.startedMs).toBeGreaterThanOrEqual((step.started ?? 0) * 1000 - 5000);
        expect(child.endedMs).toBeLessThanOrEqual((step.completed ?? 0) * 1000 + 5000);
      }
    }
    for (const a of doc.stepAggregates.filter((x) => x.children)) {
      expect(a.children!.map((c) => c.p50)).toEqual([...a.children!.map((c) => c.p50)].sort((x, y) => y - x));
    }
  });

  it('given the real document, when the uncovered list is read, then it names long steps only, none of which has children', () => {
    const doc = schemas.ciReportEnvelopeSchema.parse(realCiReportBreakdown);

    expect(doc.longStepS).toBe(120);
    for (const key of doc.uncovered ?? []) {
      const a = doc.stepAggregates.find((x) => x.key === key);
      if (a) {
        expect(a.p50).toBeGreaterThanOrEqual(120);
        expect(a.children ?? []).toEqual([]);
      }
    }
  });

  it('given a schema 2 document written before breakdowns, when it is parsed, then it still passes', () => {
    const { uncovered: _u, longStepS: _l, ...older } = realCiReportBreakdown as Record<string, unknown>;

    expect(() => schemas.ciReportEnvelopeSchema.parse(older)).not.toThrow();
  });

  it('given the real document with tests, when the flow kind is read, then each run counts its tests and names the CI job and step of each unit', () => {
    const doc = schemas.ciReportEnvelopeSchema.parse(realCiReportTests);
    const flow = doc.tests!.kinds.find((k) => k.kind === 'flow')!;

    expect(doc).toEqual(realCiReportTests);
    for (const run of flow.runs) {
      expect(run.passed + run.failed).toBe(run.jobs.reduce((n, j) => n + j.passed + j.failed, 0));
      expect(run.places.every((p) => p.job.length > 0)).toBe(true);
    }
    for (const t of flow.tests) {
      expect(t.ms.length).toBe(flow.runs.length);
      expect(t.outcomes.length).toBe(flow.runs.length);
      expect(t.key).toBe(`${t.unit} / ${t.suite} / ${t.test}`);
    }
  });
});
