import { ATTR, httpClientSpan } from './contract';
import { routeOf } from './route';
import { tracer as sharedTracer } from './registry';
import type { Tracer } from './types';

/**
 * An `http.client` span for a request that cannot go through `tracedFetch` (an XMLHttpRequest upload, for one). The caller ends it with the
 * HTTP status, or with `undefined` when no response came; a status of 500 or more, or none, is an error.
 */
export function startHttpClientSpan(method: string, url: string, tracer: Tracer = sharedTracer): { finish(status: number | undefined): void } {
  const verb = method.toUpperCase();
  const route = routeOf(url);
  const span = tracer.startSpan(httpClientSpan(verb, route), { kind: 'client', attributes: { [ATTR.httpMethod]: verb, [ATTR.httpRoute]: route } });
  return {
    finish(status) {
      if (status !== undefined) span.setAttribute('http.response.status_code', status);
      span.end({ error: status === undefined || status >= 500 });
    },
  };
}
