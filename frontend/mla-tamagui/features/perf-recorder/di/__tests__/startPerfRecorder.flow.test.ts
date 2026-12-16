import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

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

  it('given no stream URL when the recorder starts and time passes then nothing is posted', async () => {
    vi.stubEnv('EXPO_PUBLIC_PERF_STREAM_URL', '');
    const { startPerfRecorder } = await import('../startPerfRecorder');
    startPerfRecorder(() => () => undefined);
    await vi.advanceTimersByTimeAsync(3000);
    expect(posted).toHaveLength(0);
  });
});
