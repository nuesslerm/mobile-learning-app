import type { ReportingFixtures } from '../domain/ports';

const GiB = 1024 ** 3;

/** Two plans of one day, and the host they ran on. */
export const readyReporting: ReportingFixtures = {
  metricsCurrent: {
    samples: [
      { ts: 1_757_600_000, scope: 'host', name: 'host', metric: 'cpu', value: 40 },
      {
        ts: 1_757_600_000,
        scope: 'host',
        name: 'host',
        metric: 'memory_used',
        value: 3.5 * GiB,
      },
      {
        ts: 1_757_600_000,
        scope: 'container',
        name: 'vm-gateway',
        metric: 'cpu',
        value: 12,
      },
      {
        ts: 1_757_600_000,
        scope: 'container',
        name: 'vm-gateway',
        metric: 'memory',
        value: 0.5 * GiB,
      },
    ],
  },
  metricsSeries: {
    window: '24h',
    points: [
      { ts: 1_757_600_000, scope: 'host', name: 'host', metric: 'cpu', value: 40 },
      {
        ts: 1_757_600_000,
        scope: 'host',
        name: 'host',
        metric: 'memory_used',
        value: 3.5 * GiB,
      },
      {
        ts: 1_757_600_000,
        scope: 'container',
        name: 'vm-gateway',
        metric: 'cpu',
        value: 12,
      },
      {
        ts: 1_757_600_000,
        scope: 'container',
        name: 'vm-gateway',
        metric: 'memory',
        value: 0.5 * GiB,
      },
    ],
  },
  headroom: {
    resources: [
      { resource: 'cpu', used: 0.5, ceiling: 2, remaining: 1.5, unit: 'ocpu' },
      {
        resource: 'memory',
        used: 4 * GiB,
        ceiling: 12 * GiB,
        remaining: 8 * GiB,
        unit: 'bytes',
      },
    ],
  },
  plans: {
    plans: [
      {
        slug: 'coding-agent',
        units: 3,
        runIds: 6,
        resolved: 4,
        unresolved: 2,
        unpricedRuns: 0,
        days: [
          {
            day: '09-12',
            runs: 4,
            tokens: 120_000,
            cost: 1.2,
            notionalCost: 2.4,
            unpricedRuns: 0,
          },
        ],
      },
      {
        slug: 'settings-screen',
        units: 2,
        runIds: 3,
        resolved: 3,
        unresolved: 0,
        unpricedRuns: 0,
        days: [
          {
            day: '09-12',
            runs: 3,
            tokens: 40_000,
            cost: 0.4,
            notionalCost: 0.8,
            unpricedRuns: 0,
          },
        ],
      },
    ],
  },
  planDetail: {
    slug: 'coding-agent',
    startedAt: '2026-09-12T08:00:00Z',
    finishedAt: null,
    units: [
      {
        id: 'a1',
        title: 'The gateway to the reporting service',
        tier: 'unit',
        status: 'done',
        seconds: 120,
        opencodeUsd: 0.5,
        opencodeTokens: 20_000,
        runIds: ['run-001', 'run-002', 'run-003'],
        resolved: 1,
        unresolved: 2,
        runs: [
          {
            runId: 'run-001',
            model: 'claude-haiku-4-5',
            pool: 'openrouter',
            cost: 0.2,
            tokens: 8_000,
            durationMs: 60_000,
            day: '09-12',
            priced: true,
            notionalCost: 0.4,
          },
        ],
      },
      {
        id: 'a2',
        title: 'The plan bars join the unresolved count',
        tier: 'unit',
        status: 'done',
        seconds: null,
        opencodeUsd: null,
        opencodeTokens: null,
        runIds: ['run-004'],
        resolved: 1,
        unresolved: 0,
        runs: [
          {
            runId: 'run-004',
            model: 'claude-sonnet-5',
            pool: 'openrouter',
            cost: 0.8,
            tokens: 12_000,
            durationMs: 120_000,
            day: '09-12',
            priced: true,
            notionalCost: 1.6,
          },
        ],
      },
    ],
    runIds: 4,
    resolved: 2,
    unresolved: 2,
    unpricedRuns: 0,
    days: [
      {
        day: '09-12',
        runs: 2,
        tokens: 20_000,
        cost: 1.0,
        notionalCost: 2.0,
        unpricedRuns: 0,
      },
    ],
  },
  run: {
    runId: 'run-001',
    ts: '2026-09-12T08:30:00Z',
    day: '09-12',
    model: 'claude-haiku-4-5',
    pool: 'openrouter',
    cost: 0.2,
    tokens: 8_000,
    durationMs: 60_000,
    priced: true,
    notionalCost: 0.4,
  },
};
