import { describe, expect, it } from 'vitest';
import { createTracer } from '../core/tracer';
import { routeOf } from '../core/route';
import { memoryExporter } from './memoryExporter';
import { createTracedFetch } from './tracedFetch';

function setup(respond: (input: string, init?: RequestInit) => Promise<Response>) {
  const exporter = memoryExporter();
  const tracer = createTracer({ exporter, nowMs: () => 1, randomHex: (b) => 'c'.repeat(b * 2), onExportError: () => undefined });
  const seen: { input: string; init?: RequestInit }[] = [];
  const traced = createTracedFetch({ tracer, fetch: (input, init) => { seen.push({ input, init }); return respond(input, init); } });
  return { traced, exporter, seen };
}

describe('tracedFetch', () => {
  it('given urls, when routed, then ids and credentials become {id} and host and query are dropped', () => {
    expect(routeOf('https://api.example.com/v1/tasks/42?token=secret')).toBe('/v1/tasks/{id}');
    expect(routeOf('http://h:9/ords/chat/a1b2c3d4e5f6a7b8c9d0/rows')).toBe('/ords/chat/{id}/rows');
    expect(routeOf('https://h')).toBe('/');
  });

  it('given a successful call, when traced, then a client span names the method and route and carries the status and no traceparent', async () => {
    const { traced, exporter, seen } = setup(async () => new Response('{}', { status: 200 }));

    await traced.fetch('https://h/v1/tasks/7', { method: 'post' });

    expect(exporter.spans[0]).toMatchObject({ name: 'http.client POST /v1/tasks/{id}', kind: 'client', error: false, attributes: { 'http.request.method': 'POST', 'http.route': '/v1/tasks/{id}', 'http.response.status_code': 200 } });
    expect(seen[0]!.init).toEqual({ method: 'post' });
  });

  it('given an internal call, when traced, then the request carries the span traceparent and existing headers stay', async () => {
    const { traced, exporter, seen } = setup(async () => new Response('{}'));

    await traced.fetchInternal('https://own/v1/x', { headers: { Authorization: 'Bearer t' } });

    const sent = (seen[0]!.init?.headers as Record<string, string>);
    expect(sent.Authorization).toBe('Bearer t');
    expect(sent.traceparent).toBe(`00-${exporter.spans[0]!.traceId}-${exporter.spans[0]!.spanId}-01`);
  });

  it('given a 503 and a network failure, when traced, then both spans are errors and the failure still reaches the caller', async () => {
    const unavailable = setup(async () => new Response('', { status: 503 }));
    await unavailable.traced.fetch('https://h/a');
    expect(unavailable.exporter.spans[0]!.error).toBe(true);

    const down = setup(async () => { throw new TypeError('network'); });
    await expect(down.traced.fetch('https://h/a')).rejects.toThrow('network');
    expect(down.exporter.spans[0]!.error).toBe(true);
  });
});
