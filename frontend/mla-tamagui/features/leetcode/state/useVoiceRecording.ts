import { Logger } from '@lib/logging';
import { useCallback, useMemo, useSyncExternalStore } from 'react';

import type { AudioRecordingPort, VoiceRecording } from '../domain/ports';
import { useLeetCodePorts } from './ports';

const BAR_COUNT = 14;

export type { VoiceRecording };

export interface UseVoiceRecordingResult {
  isRecording: boolean;
  durationMs: number;
  /**
   * Rolling window of the last BAR_COUNT real mic-level samples (0-1, oldest
   * first) -- drives the waveform so it only wobbles while actual speech is
   * being picked up, rather than animating on a fixed timer regardless of
   * whether anyone is talking. Empty while not recording.
   */
  amplitudes: number[];
  startRecording: () => Promise<void>;
  cancelRecording: () => Promise<void>;
  stopRecording: () => Promise<VoiceRecording | null>;
}

type RecordingSnapshot = Pick<UseVoiceRecordingResult, 'isRecording' | 'durationMs' | 'amplitudes'>;
const idle: RecordingSnapshot = { isRecording: false, durationMs: 0, amplitudes: [] };
const getServerSnapshot = () => idle;

function createVoiceRecordingState(audio: AudioRecordingPort) {
  let snapshot = idle;
  let unsubscribe: (() => void) | undefined;
  const listeners = new Set<() => void>();

  function publish(next: RecordingSnapshot) {
    snapshot = next;
    for (const listener of listeners) listener();
  }

  return {
    subscribe(listener: () => void) {
      listeners.add(listener);
      unsubscribe ??= audio.subscribe(({ isRecording, durationMs, level }) => {
        publish({
          isRecording,
          durationMs,
          amplitudes: isRecording ? [...snapshot.amplitudes, level].slice(-BAR_COUNT) : [],
        });
      });
      return () => {
        listeners.delete(listener);
        if (listeners.size === 0) {
          unsubscribe?.();
          unsubscribe = undefined;
        }
      };
    },
    getSnapshot: () => snapshot,
    clearWaveform: () => publish({ ...snapshot, amplitudes: [] }),
    prepare: () => publish({ ...snapshot, durationMs: 0, amplitudes: [] }),
  };
}

export function useVoiceRecording(): UseVoiceRecordingResult {
  const { audio } = useLeetCodePorts();
  const recording = useMemo(() => createVoiceRecordingState(audio), [audio]);
  const snapshot = useSyncExternalStore(recording.subscribe, recording.getSnapshot, getServerSnapshot);

  const startRecording = useCallback(async () => {
    const granted = await audio.requestPermission();
    if (!granted) {
      Logger.warn('voice_edit.record.permission_denied');
      return;
    }

    recording.prepare();
    try {
      await audio.start();
    } catch (err) {
      Logger.withError(err).error('voice_edit.record.start_failed');
      throw err;
    }
  }, [audio, recording]);

  const stopRecording = useCallback(async (): Promise<VoiceRecording | null> => {
    recording.clearWaveform();
    try {
      return await audio.stop();
    } catch (err) {
      Logger.withError(err).error('voice_edit.record.stop_failed');
      throw err;
    }
  }, [audio, recording]);

  const cancelRecording = useCallback(async () => {
    recording.clearWaveform();
    if (audio.cancel) await audio.cancel();
    else await audio.stop();
  }, [audio, recording]);

  return {
    cancelRecording,
    ...snapshot,
    startRecording,
    stopRecording,
  };
}
