import type { AttributeValue, Attributes, FinishedSpan, Span, SpanContext, StartOptions, Tracer } from './types';
import type { SpanExporter } from '../ports/SpanExporter';

export type TracerDeps = {
  exporter: SpanExporter;
  /** Milliseconds since the Unix epoch, with a fraction. */
  nowMs: () => number;
  /** `bytes` random bytes as lowercase hex. */
  randomHex: (bytes: number) => string;
  /** Called when an exporter throws, which it should not. */
  onExportError: (error: unknown) => void;
};

/** Unix nanoseconds as a decimal string, without BigInt: whole milliseconds, then the fraction in nanoseconds. */
export function toUnixNano(ms: number): string {
  const whole = Math.floor(ms);
  const rest = String(Math.round((ms - whole) * 1e6)).padStart(6, '0');
  return `${whole}${rest}`;
}

const isPromiseLike = (value: unknown): value is PromiseLike<unknown> =>
  typeof value === 'object' && value !== null && typeof (value as { then?: unknown }).then === 'function';

export function createTracer(deps: TracerDeps): Tracer {
  const stack: Span[] = [];

  const startSpan: Tracer['startSpan'] = (name, options: StartOptions = {}) => {
    const parent: SpanContext | undefined = options.parent ?? stack[stack.length - 1];
    const traceId = parent?.traceId ?? deps.randomHex(16);
    const spanId = deps.randomHex(8);
    const attributes: Attributes = { ...options.attributes };
    const startMs = options.startMs ?? deps.nowMs();
    let ended = false;
    return {
      traceId,
      spanId,
      setAttribute(key: string, value: AttributeValue) {
        attributes[key] = value;
      },
      traceparent: () => `00-${traceId}-${spanId}-01`,
      end(endOptions) {
        if (ended) return;
        ended = true;
        const finished: FinishedSpan = {
          traceId,
          spanId,
          parentSpanId: parent?.spanId,
          name,
          kind: options.kind ?? 'internal',
          startUnixNano: toUnixNano(startMs),
          endUnixNano: toUnixNano(Math.max(endOptions?.endMs ?? deps.nowMs(), startMs)),
          attributes,
          error: endOptions?.error === true,
        };
        try {
          deps.exporter.export([finished]);
        // oxlint-disable-next-line mobile-learn/no-unhandled-catch -- this library sits below the logger; the failure goes to the host's onExportError
        } catch (error) {
          deps.onExportError(error);
        }
      },
    };
  };

  const within: Tracer['within'] = (span, fn) => {
    stack.push(span);
    try {
      return fn();
    } finally {
      stack.splice(stack.lastIndexOf(span), 1);
    }
  };

  return {
    startSpan,
    active: () => stack[stack.length - 1],
    within,
    trace(name, options, fn) {
      const span = startSpan(name, options);
      let result: ReturnType<typeof fn>;
      try {
        result = within(span, () => fn(span));
      } catch (error) {
        span.end({ error: true });
        throw error;
      }
      if (isPromiseLike(result)) {
        return Promise.resolve(result).then(
          (value) => {
            span.end();
            return value;
          },
          (error: unknown) => {
            span.end({ error: true });
            throw error;
          }
        ) as ReturnType<typeof fn>;
      }
      span.end();
      return result;
    },
  };
}
