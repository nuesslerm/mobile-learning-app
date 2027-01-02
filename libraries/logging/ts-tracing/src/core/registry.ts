import type { Span, Tracer } from './types';

const inertSpan: Span = {
  traceId: '0'.repeat(32),
  spanId: '0'.repeat(16),
  setAttribute: () => undefined,
  end: () => undefined,
  traceparent: () => `00-${'0'.repeat(32)}-${'0'.repeat(16)}-00`,
};

/** What `tracer` is until the host configures one: it runs the work and records nothing. */
const inertTracer: Tracer = {
  startSpan: () => inertSpan,
  trace: (_name, _options, fn) => fn(inertSpan),
  within: (_span, fn) => fn(),
  active: () => undefined,
};

let current: Tracer = inertTracer;

/** The host calls this once at start (like `configureLogger`); until then every span is inert. */
export function configureTracer(tracer: Tracer): void {
  current = tracer;
}

/** The one tracer every feature uses, so no feature imports app code to get it. */
export const tracer: Tracer = {
  startSpan: (name, options) => current.startSpan(name, options),
  trace: (name, options, fn) => current.trace(name, options, fn),
  within: (span, fn) => current.within(span, fn),
  active: () => current.active(),
};
