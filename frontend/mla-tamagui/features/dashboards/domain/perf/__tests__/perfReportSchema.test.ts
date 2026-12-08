import { describe, expect, it } from 'vitest';

import fixture from '../../../testing/perfReportDocument.json';
import { perfReportEnvelopeSchema } from '../perfReportSchema';

const clone = () => structuredClone(fixture) as Record<string, any>;

describe('the perf report schema', () => {
  it('given a document printed by wf perf report --json, when it is parsed, then the regression and trend survive', () => {
    const parsed = perfReportEnvelopeSchema.parse(fixture);

    expect(parsed.summary).toEqual({ regressed: 1, improved: 0, same: 1 });
    expect(parsed.reports[0]?.regressions.find((r) => r.metric === 'frame_p95_ms')).toMatchObject({ verdict: 'regressed', delta_pct: 100 });
    expect(parsed.reports[0]?.trend['android.frameP95Ms']?.map((p) => p.sha)).toEqual(['aaa', 'bbb']);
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

  it('given an error envelope with ok false, when it is parsed, then the schema rejects it', () => {
    expect(perfReportEnvelopeSchema.safeParse({ ok: false, error: 'no performance database' }).success).toBe(false);
  });
});
