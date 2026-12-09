import { describe, expect, it } from 'vitest';

import { ciJobHitRateSchema, ciMissReasonSchema } from '../../index';
import { ciJobHitRateFixture, ciMissReasonFixture } from '../../testing/index';

describe('the ci-store schemas', () => {
  it('given a job hit rate row, when it is parsed, then every count survives as a number', () => {
    expect(ciJobHitRateSchema.parse(ciJobHitRateFixture)).toEqual(ciJobHitRateFixture);
  });

  it('given a miss reason without its hash, when it is parsed, then the schema rejects it', () => {
    const { hash: _hash, ...withoutHash } = ciMissReasonFixture;

    expect(ciMissReasonSchema.safeParse(ciMissReasonFixture).success).toBe(true);
    expect(ciMissReasonSchema.safeParse(withoutHash).success).toBe(false);
  });
});
