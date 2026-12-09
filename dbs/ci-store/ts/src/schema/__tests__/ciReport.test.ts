import { describe, expect, it } from 'vitest';

import * as schemas from '../../index';
import { realCiReportDocument } from '../../testing/index';

describe('the ci-store report document printed over the real ledger', () => {
  it('given the real document, when it is parsed as an envelope, then it passes and no field is dropped', () => {
    expect(schemas.ciReportEnvelopeSchema.parse(realCiReportDocument)).toEqual(realCiReportDocument);
  });

  it('given the real document, when a run is read, then it keeps skipped jobs and a timed step list for the dashboard to count and rank', () => {
    const run = schemas.ciReportEnvelopeSchema.parse(realCiReportDocument).runs[0]!;

    expect(run.jobs.some((j) => j.conclusion === 'skipped')).toBe(true);
    expect(run.steps.every((s) => s.secs > 0)).toBe(true);
  });

  it('given a document without the ok flag, when it is parsed as an envelope, then it is refused but parses as a document', () => {
    const { ok: _ok, ...document } = realCiReportDocument;

    expect(schemas.ciReportEnvelopeSchema.safeParse(document).success).toBe(false);
    expect(schemas.ciReportDocumentSchema.safeParse(document).success).toBe(true);
  });
});
