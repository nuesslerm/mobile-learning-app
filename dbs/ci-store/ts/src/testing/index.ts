import type { CiJobHitRate } from '../schema/CiJobHitRate';
import type { CiMissReason } from '../schema/CiMissReason';

export const ciJobHitRateFixture: CiJobHitRate = { job: 'backend_core', tasks: 40, replayed: 31, new_hash: 6, seen_before: 3 };

export const ciMissReasonFixture: CiMissReason = { run_id: '1001', task: 'backend:test', hash: 'abc123', reason: 'new_hash', detail: 'src changed' };
