export * from './core/contract';
export { configureTracer, tracer } from './core/registry';
export { isTraced, tracedPort } from './core/tracedPort';
export { settleActiveScreens, startScreenTrace, type ScreenTrace, type ScreenTraceDeps } from './core/screenTrace';
export { durationMs, filtering } from './adapters/filtering';
export { observing } from './adapters/observing';
export { createTracer, toUnixNano, type TracerDeps } from './core/tracer';
export type { AttributeValue, Attributes, FinishedSpan, Span, SpanContext, SpanKind, StartOptions, Tracer } from './core/types';
export type { SpanExporter } from './ports/SpanExporter';
export { batching, type BatchingOptions } from './adapters/batching';
export { chain } from './adapters/chain';
export { logExporter } from './adapters/logExporter';
export { memoryExporter, noopExporter } from './adapters/memoryExporter';
export { otlpBody, otlpHttpExporter, type OtlpHttpOptions } from './adapters/otlp';
export { routeOf } from './core/route';
export { startHttpClientSpan } from './core/httpSpan';
export { createTracedFetch, type TracedFetch, type TracedFetchDeps } from './adapters/tracedFetch';

import { createTracedFetch } from './adapters/tracedFetch';
import { tracer } from './core/registry';

/** `fetch` and `fetchInternal` of the shared tracer and the global `fetch`: what every call site uses in place of a bare `fetch`. */
export const { fetch: tracedFetch, fetchInternal: tracedFetchInternal } = createTracedFetch({
  tracer,
  fetch: (input, init) => fetch(input, init),
});
