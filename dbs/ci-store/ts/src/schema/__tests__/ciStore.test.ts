import { describe, expect, it } from 'vitest';

import { ciJobHitRateSchema } from '../../index';
import { ciJobHitRateFixture } from '../../testing/index';

describe('the ci-store schemas', () => {
  it('given a job hit rate row, when it is parsed, then every count survives as a number', () => {
    expect(ciJobHitRateSchema.parse(ciJobHitRateFixture)).toEqual(ciJobHitRateFixture);
  });
});
