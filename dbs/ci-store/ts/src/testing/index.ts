import type { CiJobHitRate } from '../schema/CiJobHitRate';
import type { CiMissReason } from '../schema/CiMissReason';

export const ciJobHitRateFixture: CiJobHitRate = { job: 'backend_core', tasks: 40, replayed: 31, new_hash: 6, seen_before: 3 };

export const ciMissReasonFixture: CiMissReason = { run_id: '1001', task: 'backend:test', hash: 'abc123', reason: 'new_hash', detail: 'src changed' };

// Rows exported from the sealed CI ledger on the state ref (runs of 2026-12-05 to 2026-12-09), the repo owner written as `owner/repo` in two URL fields; the derived records are projections of the exported task, job and step rows.
export { default as realCiRows } from './real/ciRows.json';

// `wf ci db report` over the real ledger, trimmed to 3 runs; the only edit is `source`, which held a local path.
export { default as realCiReportDocument } from './real/ciReportDocument.json';
