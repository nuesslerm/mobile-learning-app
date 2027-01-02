import type { DeviceRecording } from '@lib/app-platform';
import { afterEach, expect, it, vi } from 'vitest';
import { deviceAudio } from '../deviceAudio';

afterEach(() => {
  vi.useRealTimers();
});

it('cancels a delayed clip and submits only the next recording with its own duration', async () => {
  // Given two recordings with the first awaiting delivery
  vi.useFakeTimers();
  const first = Promise.withResolvers<DeviceRecording>();
  const file = { uri: 'file:///second.wav', mime: 'audio/wav' };
  const clips = [first.promise, Promise.resolve({ stop: async () => file, cancel: async () => {} })];
  const audio = deviceAudio({ record: () => clips.shift()!, pick: async () => [], paste: async () => ({ text: '' }) });
  let active = false;
  let cancelled = false;
  const unsubscribe = audio.subscribe((state) => { active = state.isRecording; });

  // When the user cancels the first, starts again and the first arrives late
  const started = audio.start();
  const cancellation = audio.cancel!();
  await audio.start();
  first.resolve({ stop: async () => { throw new Error('Already cancelled'); }, cancel: async () => { cancelled = true; } });
  await Promise.all([started, cancellation]);
  vi.advanceTimersByTime(1800);

  // Then only the second file can be sent and its timer returns to idle
  expect(cancelled).toBe(true);
  expect(active).toBe(true);
  expect(await audio.stop()).toEqual({ uri: file.uri, mimeType: file.mime, durationMs: 1800 });
  expect(active).toBe(false);
  expect(await audio.stop()).toBeNull();
  unsubscribe();
});

it('keeps missing input visible and allows a new attempt', async () => {
  // Given an empty input queue
  let available = false;
  const audio = deviceAudio({
    async record() {
      if (!available) throw new Error('Missing device input for microphone.');
      return { stop: async () => ({ uri: 'file:///ready.m4a', mime: 'audio/mp4' }), cancel: async () => {} };
    },
    pick: async () => [],
    paste: async () => ({ text: '' }),
  });

  // When a recording fails, there is nothing to send
  await expect(audio.start()).rejects.toThrow('Missing device input for microphone.');
  expect(await audio.stop()).toBeNull();

  // Then a newly queued recording can be sent
  available = true;
  await audio.start();
  expect(await audio.stop()).toMatchObject({ uri: 'file:///ready.m4a', mimeType: 'audio/mp4' });
});
