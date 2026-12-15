import { tracedFetchInternal } from '@lib/tracing';
import type { SampleSink } from '../domain/ports';

export function createHttpSink(baseUrl: string): SampleSink {
  return {
    async send(samples) {
      const response = await tracedFetchInternal(`${baseUrl}/samples`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(samples) });
      if (!response.ok) throw new Error(`perf stream answered ${response.status}`);
    },
  };
}
