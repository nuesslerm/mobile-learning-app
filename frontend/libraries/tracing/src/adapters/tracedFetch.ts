import { ATTR, httpClientSpan } from '../core/contract';
import { routeOf } from '../core/route';
import type { Tracer } from '../core/types';

type FetchLike = (input: string, init?: RequestInit) => Promise<Response>;

export type TracedFetchDeps = {
  tracer: Tracer;
  fetch: FetchLike;
};

export type TracedFetch = {
  /** `fetch` inside an `http.client` span. Nothing is added to the request. */
  fetch: FetchLike;
  /** As `fetch`, and adds the span's `traceparent` so the callee's spans join this trace. Only for services of this repo. */
  fetchInternal: FetchLike;
};

export function createTracedFetch({ tracer, fetch }: TracedFetchDeps): TracedFetch {
  const send = (propagate: boolean): FetchLike => async (input, init) => {
    const method = (init?.method ?? 'GET').toUpperCase();
    const route = routeOf(input);
    const span = tracer.startSpan(httpClientSpan(method, route), {
      kind: 'client',
      attributes: { [ATTR.httpMethod]: method, [ATTR.httpRoute]: route },
    });
    const headers = propagate ? { ...(init?.headers as Record<string, string> | undefined), traceparent: span.traceparent() } : init?.headers;
    try {
      const response = await fetch(input, propagate ? { ...init, headers } : init);
      span.setAttribute('http.response.status_code', response.status);
      span.end({ error: response.status >= 500 });
      return response;
    } catch (error) {
      span.end({ error: true });
      throw error;
    }
  };
  return { fetch: send(false), fetchInternal: send(true) };
}
