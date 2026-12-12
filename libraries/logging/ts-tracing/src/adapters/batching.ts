import type { FinishedSpan } from '../core/types';
import type { SpanExporter } from '../ports/SpanExporter';

export type BatchingOptions = {
  maxBatch: number;
  flushAfterMs: number;
  setTimer: (run: () => void, ms: number) => unknown;
  clearTimer: (timer: unknown) => void;
};

/** Holds spans until `maxBatch` are waiting or `flushAfterMs` has passed, then hands them on in one batch: one request, not one per span. */
export function batching(inner: SpanExporter, { maxBatch, flushAfterMs, setTimer, clearTimer }: BatchingOptions): SpanExporter {
  let waiting: FinishedSpan[] = [];
  let timer: unknown;
  const send = () => {
    if (timer !== undefined) clearTimer(timer);
    timer = undefined;
    const batch = waiting;
    waiting = [];
    if (batch.length > 0) inner.export(batch);
  };
  return {
    export(spans) {
      waiting.push(...spans);
      if (waiting.length >= maxBatch) send();
      else if (timer === undefined) timer = setTimer(send, flushAfterMs);
    },
    async flush() {
      send();
      await inner.flush?.();
    },
  };
}
