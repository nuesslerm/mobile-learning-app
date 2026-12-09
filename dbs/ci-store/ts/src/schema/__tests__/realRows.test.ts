import { describe, expect, it } from 'vitest';

import * as schemas from '../../index';
import { realCiRows } from '../../testing/index';

const models = {
  CiRun: schemas.ciRunSchema,
  CiJob: schemas.ciJobSchema,
  CiStep: schemas.ciStepSchema,
  CiTask: schemas.ciTaskSchema,
  CiCommand: schemas.ciCommandSchema,
  CiCacheEvent: schemas.ciCacheEventSchema,
  CiUnit: schemas.ciUnitSchema,
  CiTest: schemas.ciTestSchema,
  CiConcurrency: schemas.ciConcurrencySchema,
  TestResult: schemas.testResultSchema,
  WfUsage: schemas.wfUsageSchema,
  CiJobResources: schemas.ciJobResourcesSchema,
  CiStepResources: schemas.ciStepResourcesSchema,
  CiTaskResources: schemas.ciTaskResourcesSchema,
  CiMissReason: schemas.ciMissReasonSchema,
  CiJobHitRate: schemas.ciJobHitRateSchema,
} as const;

const rowsOf = (name: string) => (realCiRows as Record<string, unknown[]>)[name] ?? [];

describe('the ci-store schemas on rows exported from the real ledger', () => {
  it.each(Object.entries(models))('given real %s rows, when each is parsed, then it passes and no field is dropped', (name, schema) => {
    const rows = rowsOf(name);

    expect(rows.length).toBeGreaterThan(0);
    for (const row of rows) {
      expect(schema.parse(row)).toEqual(row);
    }
  });

  it('given the real task row that ran, when it is parsed, then its miss reason and resource columns are filled and its cache columns are null', () => {
    const ran = schemas.ciTaskSchema.array().parse(rowsOf('CiTask')).find((t) => t.outcome === 'ran');

    expect(ran).toMatchObject({ miss_reason: expect.any(String), cores_used: expect.any(Number), cache_stage: null, restored_key: null });
  });

  it('given the real task row that replayed, when it is parsed, then it has no miss reason and no resource columns', () => {
    const hit = schemas.ciTaskSchema.array().parse(rowsOf('CiTask')).find((t) => t.outcome === 'hit');

    expect(hit).toMatchObject({ miss_reason: null, cores_used: null, cpu_avg: null });
  });

  it('given the real job placeholder the sampler left, when it is parsed, then its job facts are empty and its resource columns are filled', () => {
    const placeholder = schemas.ciJobSchema.array().parse(rowsOf('CiJob')).find((j) => j.ts === 0);

    expect(placeholder).toMatchObject({ sha: '', kind: '', conclusion: null, cores: 4 });
  });

  it.each(['HealthReport', 'CiMetric'])('given the real ledger holds no %s row, when the export is read, then it is empty, so the schema is proved on a built row only', (name) => {
    expect(rowsOf(name)).toEqual([]);
    expect(schemas.healthReportSchema.safeParse({ key: 'k', ts: 1, row: '{}' }).success).toBe(true);
    expect(schemas.ciMetricSchema.safeParse({ run_id: '1', ts: 1, metric: 'm', scope: 's', name: 'n', value: 1 }).success).toBe(true);
  });

  it('given a real row with its run id removed, when it is parsed, then the schema rejects it', () => {
    const { run_id: _runId, ...withoutRunId } = rowsOf('CiTask')[0] as Record<string, unknown>;

    expect(schemas.ciTaskSchema.safeParse(withoutRunId).success).toBe(false);
  });
});
