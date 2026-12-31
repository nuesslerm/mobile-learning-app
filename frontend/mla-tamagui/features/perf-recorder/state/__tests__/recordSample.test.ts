import { bindUseCases } from '@lib/use-case';
import { describe, expect, it } from 'vitest';

import type { Sample } from '../../domain/sample';
import { recordSampleHandler } from '../recordSample';

describe('RecordSample', () => {
  it('given the sources when it runs then one sample carries the metrics, the render totals and the events', async () => {
    // Given one reading of each source
    const sent: Sample[] = [];
    const run = bindUseCases(
      { RecordSample: recordSampleHandler },
      {
        metrics: { read: () => ({ jsFps: 59, uiFps: 60, cpu: 12, memMb: 80 }) },
        renders: { drain: () => ({ commits: 2, renders: 9, renderMs: 3.5 }) },
        events: { drain: () => [{ t: 1100, durationMs: 40, name: 'GET /api', error: false }] },
        sink: { send: async (samples) => void sent.push(...samples) },
        clock: { now: () => 1234 },
      },
    );

    // When the sample is recorded
    await run({ kind: 'RecordSample' });

    // Then it was sent as one
    expect(sent).toEqual([{ t: 1234, jsFps: 59, uiFps: 60, cpu: 12, memMb: 80, commits: 2, renders: 9, renderMs: 3.5, events: [{ t: 1100, durationMs: 40, name: 'GET /api', error: false }] }]);
  });
});
