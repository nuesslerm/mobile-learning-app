import { describe, expect, it } from 'vitest';
import { createHttpDispatchRunsPort } from '../dispatchRunsGateway';
import type { TokenStorePort } from '../../domain/ports';

const finished = {
  runId: 'run-1',
  prompt: 'list the files',
  agent: 'plan',
  caller: 'app-test',
  model: 'pp/m1',
  startedAt: '2026-12-01T10:00:00.000Z',
  finishedAt: '2026-12-01T10:00:02.000Z',
  status: 'finished',
  ok: true,
  tokens: { total: 3, input: 2, output: 1 },
  cost: 0.01,
  durationMs: 2000,
};

function store(token: string | null): TokenStorePort {
  return { read: async () => token, write: async () => {}, clear: async () => {} };
}

function recordingFetch(body: unknown, status = 200) {
  const calls: { url: string; headers: Record<string, string> | undefined }[] = [];
  const fetchImpl = async (url: string, init?: { headers?: Record<string, string> }) => {
    calls.push({ url, headers: init?.headers });
    return new Response(JSON.stringify(body), { status });
  };
  return { calls, fetchImpl: fetchImpl as unknown as typeof fetch };
}

describe('dispatch runs gateway against the agent', () => {
  it('Given a stored token, When the list is read with a filter, Then the agent route is called with the bearer and the runs come back', async () => {
    const { calls, fetchImpl } = recordingFetch({ runs: [finished] });
    const original = globalThis.fetch;
    globalThis.fetch = fetchImpl;
    try {
      const port = createHttpDispatchRunsPort('https://agent.example/', store('tok-1'));

      const runs = await port.gateway?.listRuns({ agent: 'plan', q: 'files' });

      expect(calls).toEqual([{ url: 'https://agent.example/runs/list?agent=plan&q=files', headers: { Authorization: 'Bearer tok-1' } }]);
      expect(runs?.map((run) => run.runId)).toEqual(['run-1']);
    } finally {
      globalThis.fetch = original;
    }
  });

  it('Given no stored token, When one run is read, Then the detail route is called without credentials and its lines come back', async () => {
    const { calls, fetchImpl } = recordingFetch({ ...finished, lines: ['{"type":"text","text":"done"}'] });
    const original = globalThis.fetch;
    globalThis.fetch = fetchImpl;
    try {
      const port = createHttpDispatchRunsPort('https://agent.example', store(null));

      const run = await port.gateway?.getRun('run-1');

      expect(calls).toEqual([{ url: 'https://agent.example/runs/detail/run-1', headers: {} }]);
      expect(run?.lines).toEqual(['{"type":"text","text":"done"}']);
    } finally {
      globalThis.fetch = original;
    }
  });

  it('Given no agent base URL, When the port is built, Then there is no gateway and the section hides', () => {
    expect(createHttpDispatchRunsPort(undefined, store(null)).gateway).toBeUndefined();
  });
});
