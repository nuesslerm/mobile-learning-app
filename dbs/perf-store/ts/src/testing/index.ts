import type { PerfReportEnvelope } from '../schema/envelope';
import fixture from './perfReportDocument.json';
import realReport from './real/perfReportDocument.json';

// A document printed by `wf perf report --json`: one regressed journey with a trend, one unchanged.
export const perfReportFixture = fixture as unknown as PerfReportEnvelope;

// `wf perf report --json --trend 3` over hosted android runs and one local React render run; the only edit is `source`, which held a local path.
export const realPerfReport = realReport as unknown as PerfReportEnvelope;
