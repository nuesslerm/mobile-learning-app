import type { SpanExporter } from '../ports/SpanExporter';

/** Each finished span as one structured log event, so the app's existing log pipeline (and with it Better Stack) carries spans too. */
export function logExporter(log: (event: string, fields: Record<string, unknown>) => void): SpanExporter {
  return {
    export(spans) {
      for (const span of spans) {
        log('span', {
          name: span.name,
          traceId: span.traceId,
          spanId: span.spanId,
          parentSpanId: span.parentSpanId,
          kind: span.kind,
          durationMs: (Number(span.endUnixNano.slice(0, -6)) - Number(span.startUnixNano.slice(0, -6))),
          error: span.error,
          ...span.attributes,
        });
      }
    },
  };
}
