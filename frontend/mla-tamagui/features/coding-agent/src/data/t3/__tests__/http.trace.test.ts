import { configureTracer, createTracer, memoryExporter } from '@lib/tracing';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { json } from '../http';

describe('the T3 http client', () => {
  afterEach(() => vi.unstubAllGlobals());

  it('given a host that answers, when the app calls it, then one client span names the route, carries the status and the request has the trace header', async () => {
    const exporter = memoryExporter();
    configureTracer(createTracer({ exporter, nowMs: () => 1, randomHex: (b) => 'd'.repeat(b * 2), onExportError: () => undefined }));
    const fetchStub = vi.fn(async () => new Response('{"ok":true}', { status: 200 }));
    vi.stubGlobal('fetch', fetchStub);

    await json('https://desk.example', '/api/mobile/threads/12345', { headers: { Authorization: 'Bearer t' } });

    expect(exporter.spans.map((s) => [s.name, s.error, s.attributes['http.response.status_code']])).toEqual([['http.client GET /api/mobile/threads/{id}', false, 200]]);
    const headers = (fetchStub.mock.calls[0] as unknown as [string, RequestInit])[1].headers as Record<string, string>;
    expect(headers.traceparent).toMatch(/^00-d{32}-d{16}-01$/);
    expect(headers.Authorization).toBe('Bearer t');
  });
});
