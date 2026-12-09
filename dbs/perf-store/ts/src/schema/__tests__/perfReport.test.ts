import { describe, expect, it } from 'vitest';

import { perfReportDocumentSchema, perfReportEnvelopeSchema, perfRunSchema } from '../../index';
import { perfReportFixture } from '../../testing/index';

const clone = () => structuredClone(perfReportFixture) as Record<string, any>;

describe('the perf-store schemas', () => {
  it('given a document printed by wf perf report --json, when it is parsed, then the regression and trend survive', () => {
    const parsed = perfReportEnvelopeSchema.parse(perfReportFixture);

    expect(parsed.summary).toEqual({ regressed: 1, improved: 0, same: 1 });
    expect(parsed.reports[0]?.regressions.find((r) => r.metric === 'frame_p95_ms')).toMatchObject({ verdict: 'regressed', delta_pct: 100 });
    expect(parsed.reports[0]?.trend['android.frameP95Ms']?.map((p) => p.sha)).toEqual(['aaa', 'bbb']);
  });

  it('given the same document without the envelope flag, when the generated document schema parses it, then it passes', () => {
    expect(perfReportDocumentSchema.safeParse(perfReportFixture).success).toBe(true);
  });

  it('given a document without its summary, when it is parsed, then the schema rejects it', () => {
    const { summary: _summary, ...withoutSummary } = clone();

    expect(perfReportEnvelopeSchema.safeParse(withoutSummary).success).toBe(false);
  });

  it('given a journey run without its app_sha, when it is parsed, then the schema rejects it', () => {
    const doc = clone();
    delete doc.reports[0].run.app_sha;

    expect(perfReportEnvelopeSchema.safeParse(doc).success).toBe(false);
  });

  it('given a run whose nullable boot_ms is null, when it is parsed, then it passes, and a string boot_ms does not', () => {
    const run = clone().reports[0].run;

    expect(perfRunSchema.safeParse({ ...run, boot_ms: null }).success).toBe(true);
    expect(perfRunSchema.safeParse({ ...run, boot_ms: 'fast' }).success).toBe(false);
  });

  it('given an error envelope with ok false, when it is parsed, then the schema rejects it', () => {
    expect(perfReportEnvelopeSchema.safeParse({ ok: false, error: 'no performance database' }).success).toBe(false);
  });
});
