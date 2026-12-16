import { describe, expect, it } from 'vitest';
import type { Sample } from '../../domain/sample';
import { createRecorder } from '../recorder';

function rig(overrides: { send?: (s: Sample[]) => Promise<void> } = {}) {
  const sent: Sample[] = [];
  let tickNow: (() => void) | null = null;
  let stopped = false;
  const recorder = createRecorder({
    metrics: { read: () => ({ jsFps: 59, uiFps: 60, cpu: 12, memMb: 80 }) },
    renders: { drain: () => ({ commits: 2, renders: 9, renderMs: 3.5 }) },
    events: { drain: () => [{ t: 1100, durationMs: 40, name: 'GET /api', error: false }] },
    sink: { send: overrides.send ?? (async (samples) => void sent.push(...samples)) },
    clock: { now: () => 1234 },
    scheduler: { every: (_ms, run) => { tickNow = run; return () => { stopped = true; }; } },
  });
  return { recorder, sent, fire: () => tickNow?.(), isStopped: () => stopped };
}

describe('recorder', () => {
  it('given the sources when a tick runs then one sample carries the metrics and the render totals', async () => {
    const { recorder, sent } = rig();
    await recorder.tick();
    expect(sent).toEqual([{ t: 1234, jsFps: 59, uiFps: 60, cpu: 12, memMb: 80, commits: 2, renders: 9, renderMs: 3.5, events: [{ t: 1100, durationMs: 40, name: 'GET /api', error: false }] }]);
  });

  it('given a sink that fails when a tick runs then the next tick still runs', async () => {
    let calls = 0;
    const { recorder } = rig({ send: async () => { calls += 1; if (calls === 1) throw new Error('down'); } });
    await recorder.tick();
    await recorder.tick();
    expect(calls).toBe(2);
  });

  it('given a started recorder when stopped then the schedule is cancelled', () => {
    const { recorder, isStopped } = rig();
    recorder.start();
    recorder.stop();
    expect(isStopped()).toBe(true);
  });
});
