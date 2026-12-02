import { describe, expect, it } from 'vitest';

import { headroomResponseSchema, metricsCurrentResponseSchema, metricsSeriesResponseSchema } from '../reportingSchema';

describe('the reporting response schemas', () => {
  it('given a current-metrics response with one sample, when it is parsed, then the sample keeps its fields', () => {
    const sample = { ts: 1, scope: 'vm', name: 'rca', metric: 'cpu', value: 0.5 };

    const parsed = metricsCurrentResponseSchema.parse({ samples: [sample] });

    expect(parsed.samples).toEqual([sample]);
  });

  it('given a series response without its window, when it is parsed, then the schema rejects it', () => {
    const result = metricsSeriesResponseSchema.safeParse({ points: [] });

    expect(result.success).toBe(false);
  });

  it('given a headroom report with an unknown resource, when it is parsed, then the schema rejects it', () => {
    const result = headroomResponseSchema.safeParse({ resources: [{ resource: 'gpu', used: 1, ceiling: 2, remaining: 1, unit: 'ocpu' }] });

    expect(result.success).toBe(false);
  });

  it('given a headroom report for memory in bytes, when it is parsed, then it is accepted', () => {
    const result = headroomResponseSchema.safeParse({ resources: [{ resource: 'memory', used: 1, ceiling: 4, remaining: 3, unit: 'bytes' }] });

    expect(result.success).toBe(true);
  });
});
