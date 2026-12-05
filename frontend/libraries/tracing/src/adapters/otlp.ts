import type { AttributeValue, FinishedSpan, SpanKind } from '../core/types';
import type { SpanExporter } from '../ports/SpanExporter';

const KIND: Record<SpanKind, number> = { internal: 1, server: 2, client: 3 };

const anyValue = (value: AttributeValue) =>
  typeof value === 'boolean' ? { boolValue: value }
  : typeof value === 'number' ? (Number.isInteger(value) ? { intValue: String(value) } : { doubleValue: value })
  : { stringValue: value };

/** The OTLP/HTTP JSON body of a batch: the wire format the Rust receiver of `wf --performance` and Better Stack accept. */
export function otlpBody(spans: FinishedSpan[], resource: Record<string, AttributeValue>): object {
  return {
    resourceSpans: [{
      resource: { attributes: Object.entries(resource).map(([key, value]) => ({ key, value: anyValue(value) })) },
      scopeSpans: [{
        scope: { name: String(resource['service.name'] ?? 'app') },
        spans: spans.map((span) => ({
          traceId: span.traceId,
          spanId: span.spanId,
          ...(span.parentSpanId ? { parentSpanId: span.parentSpanId } : {}),
          name: span.name,
          kind: KIND[span.kind],
          startTimeUnixNano: span.startUnixNano,
          endTimeUnixNano: span.endUnixNano,
          attributes: Object.entries(span.attributes).map(([key, value]) => ({ key, value: anyValue(value) })),
          ...(span.error ? { status: { code: 2 } } : {}),
        })),
      }],
    }],
  };
}

export type OtlpHttpOptions = {
  /** Scheme and authority, e.g. `http://192.168.1.20:4318`. Spans are POSTed to `<endpoint>/v1/traces`. */
  endpoint: string;
  resource: Record<string, AttributeValue>;
  post: (url: string, body: string) => Promise<unknown>;
  onError: (error: unknown) => void;
};

/** Sends each batch to an OTLP/HTTP receiver. A failure goes to `onError` and never reaches the caller. */
export function otlpHttpExporter({ endpoint, resource, post, onError }: OtlpHttpOptions): SpanExporter {
  return {
    export(spans) {
      if (spans.length === 0) return;
      post(`${endpoint.replace(/\/+$/, '')}/v1/traces`, JSON.stringify(otlpBody(spans, resource))).catch(onError);
    },
  };
}
