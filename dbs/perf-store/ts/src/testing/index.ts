import type { PerfReportEnvelope } from '../schema/envelope';
import fixture from './perfReportDocument.json';

// A document printed by `wf perf report --json`: one regressed journey with a trend, one unchanged.
export const perfReportFixture = fixture as unknown as PerfReportEnvelope;
