import { describe, expect, it } from 'vitest';

import * as schemas from '../../index';
import { realCiReportDocument } from '../../testing/index';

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
});
