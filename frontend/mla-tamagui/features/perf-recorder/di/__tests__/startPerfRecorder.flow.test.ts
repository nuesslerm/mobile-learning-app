import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { EndedSpan } from '../../data/spanEvents';

describe('startPerfRecorder', () => {
  const posted: { url: string; body: string }[] = [];

  beforeEach(() => {
    vi.resetModules();
    vi.useFakeTimers();
    posted.length = 0;
    vi.stubGlobal('requestAnimationFrame', () => 0);
    vi.stubGlobal('fetch', async (url: string, init: { body: string }) => {
      posted.push({ url: String(url), body: init.body });
      return new Response('{"ok":true}', { status: 200 });
    });
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
    vi.unstubAllEnvs();
  });

  it('given a stream URL when the recorder starts and a second passes then one sample is posted to /samples', async () => {
    vi.stubEnv('EXPO_PUBLIC_PERF_STREAM_URL', 'http://127.0.0.1:8099');
    const { startPerfRecorder } = await import('../startPerfRecorder');
    startPerfRecorder(() => () => undefined);
    await vi.advanceTimersByTimeAsync(1000);
    const sent = posted.filter((p) => p.url === 'http://127.0.0.1:8099/samples');
    expect(sent).toHaveLength(1);
    expect(Object.keys(JSON.parse(sent[0]!.body)[0])).toEqual(expect.arrayContaining(['t', 'jsFps', 'uiFps', 'cpu', 'memMb', 'commits', 'renders', 'renderMs']));
  });

  it('given the app\'s tracer when two samples are recorded then each is a use case in the trace, and the stream does not carry the recorder itself', async () => {
    // Given a recorder that hears of every span that ends
    vi.stubEnv('EXPO_PUBLIC_PERF_STREAM_URL', 'http://127.0.0.1:8099');
    const { startPerfRecorder } = await import('../startPerfRecorder');
    const { configureTracer, createTracer } = await import('@lib/tracing');
    const listeners: ((span: EndedSpan) => void)[] = [];
    const ended: EndedSpan[] = [];
    configureTracer(createTracer({ exporter: { export: (spans) => { ended.push(...spans); for (const listener of listeners) spans.forEach(listener); } }, nowMs: Date.now, randomHex: (bytes) => 'e'.repeat(bytes * 2), onExportError: (error) => { throw error; } }));
    startPerfRecorder((listener) => { listeners.push(listener); return () => undefined; });

    // When two seconds pass
    await vi.advanceTimersByTimeAsync(2000);

    // Then both samples are use cases that succeeded, and neither sample names the recorder
    expect(ended.filter((span) => span.name === 'app.RecordSample').map((span) => span.attributes['app.outcome'])).toEqual(['ok', 'ok']);
    expect(posted.flatMap(({ body }) => JSON.parse(body)).flatMap((sample: { events: { name: string }[] }) => sample.events.map((event) => event.name))).not.toContain('app.RecordSample');
  });

  it('given no stream URL when the recorder starts and time passes then nothing is posted', async () => {
    vi.stubEnv('EXPO_PUBLIC_PERF_STREAM_URL', '');
    const { startPerfRecorder } = await import('../startPerfRecorder');
    startPerfRecorder(() => () => undefined);
    await vi.advanceTimersByTimeAsync(3000);
    expect(posted).toHaveLength(0);
  });
});
