import type { FinishedSpan } from '../core/types';
import type { SpanExporter } from '../ports/SpanExporter';

/** Passes on only the spans `keep` accepts: a leg of the chain that must stay small (an ingest with a quota) next to one that keeps everything. */
export function filtering(inner: SpanExporter, keep: (span: FinishedSpan) => boolean): SpanExporter {
  return {
    export(spans) {
      const kept = spans.filter(keep);
      if (kept.length > 0) inner.export(kept);
    },
    flush: () => inner.flush?.() ?? Promise.resolve(),
  };
}

/** Milliseconds a finished span took. */
export function durationMs(span: FinishedSpan): number {
  return (Number(span.endUnixNano.slice(0, -6)) - Number(span.startUnixNano.slice(0, -6)));
}
