import type { DeviceInputs, DeviceRecording } from '@lib/app-platform';
import type { AudioRecordingPort } from '../domain/ports';

type Listener = Parameters<AudioRecordingPort['subscribe']>[0];

export function deviceAudio(inputs: DeviceInputs): AudioRecordingPort {
  const listeners = new Set<Listener>();
  let current: Promise<DeviceRecording> | undefined;
  let timer: ReturnType<typeof setInterval> | undefined;
  let started = 0;
  function notify() {
    const isRecording = timer !== undefined;
    const durationMs = isRecording ? Date.now() - started : 0;
    for (const listener of listeners) listener({ isRecording, durationMs, level: 0 });
  }
  function release() {
    const pending = current;
    current = undefined;
    clearInterval(timer);
    timer = undefined;
    notify();
    return pending;
  }
  return {
    requestPermission: async () => true,
    async start() {
      if (current) throw new Error('Already recording.');
      const pending = inputs.record();
      current = pending;
      try {
        await pending;
        if (current !== pending) return;
        started = Date.now();
        timer = setInterval(notify, 100);
        notify();
      } catch (error) {
        if (current === pending) void release();
        throw error;
      }
    },
    async stop() {
      const durationMs = Date.now() - started;
      const recording = await release();
      if (!recording) return null;
      const { uri, mime } = await recording.stop();
      return { uri, durationMs, mimeType: mime };
    },
    async cancel() {
      const recording = await release();
      await recording?.cancel();
    },
    subscribe(listener) {
      listeners.add(listener);
      notify();
      return () => listeners.delete(listener);
    },
  };
}
