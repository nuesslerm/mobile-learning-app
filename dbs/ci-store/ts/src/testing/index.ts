import type { CiJobHitRate } from '../schema/CiJobHitRate';
import type { CiMissReason } from '../schema/CiMissReason';

export const ciJobHitRateFixture: CiJobHitRate = { job: 'backend_core', tasks: 40, replayed: 31, new_hash: 6, seen_before: 3 };

export const ciMissReasonFixture: CiMissReason = { run_id: '1001', task: 'backend:test', hash: 'abc123', reason: 'new_hash', detail: 'src changed' };

// Rows exported from the sealed CI ledger on the state ref (runs of 2026-12-05 to 2026-12-09), the repo owner written as `owner/repo` in two URL fields; the derived records are projections of the exported task, job and step rows.
export { default as realCiRows } from './real/ciRows.json';

// `wf ci db report` over the real ledger (schema 2), trimmed to the newest 3 runs, at most 2 commands per step and the 5 slowest step aggregates; `period` still counts the whole window, and `source` held a local path.
export { default as realCiReportDocument } from './real/ciReportDocument.json';

// The same report with breakdowns (ci-store 0.3), trimmed to 3 runs whose steps carry units, at most 2 commands per step, the 5 slowest aggregates and every one with children; `period` and `uncovered` cover the whole window.
export { default as realCiReportBreakdown } from './real/ciReportBreakdown.json';

// The report with its tests section (ci-store 0.4) over the real ledger, trimmed to the 5 newest runs with flow rows, their 60 slowest tests, no commands and the aggregates of their jobs of 30 s or more.
export { default as realCiReportTests } from './real/ciReportTests.json';
