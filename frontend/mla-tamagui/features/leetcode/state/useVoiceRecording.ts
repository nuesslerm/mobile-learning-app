import { Logger } from '@lib/logging';
import { useCallback, useMemo, useSyncExternalStore } from 'react';

import type { VoiceRecording } from '../domain/ports';
import { useLeetCode, type LeetCode } from './useCases';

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

function createVoiceRecordingState(run: LeetCode['run']) {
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
      unsubscribe ??= run({
        kind: 'FollowRecording',
        listener: ({ isRecording, durationMs, level }) => {
          publish({
            isRecording,
            durationMs,
            amplitudes: isRecording ? [...snapshot.amplitudes, level].slice(-BAR_COUNT) : [],
          });
        },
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
  const { run } = useLeetCode();
  const recording = useMemo(() => createVoiceRecordingState(run), [run]);
  const snapshot = useSyncExternalStore(recording.subscribe, recording.getSnapshot, getServerSnapshot);

  const startRecording = useCallback(async () => {
    recording.prepare();
    try {
      const granted = await run({ kind: 'StartRecording' });
      if (!granted) Logger.warn('voice_edit.record.permission_denied');
    } catch (err) {
      Logger.withError(err).error('voice_edit.record.start_failed');
      throw err;
    }
  }, [run, recording]);

  const stopRecording = useCallback(async (): Promise<VoiceRecording | null> => {
    recording.clearWaveform();
    try {
      return await run({ kind: 'StopRecording' });
    } catch (err) {
      Logger.withError(err).error('voice_edit.record.stop_failed');
      throw err;
    }
  }, [run, recording]);

  const cancelRecording = useCallback(async () => {
    recording.clearWaveform();
    await run({ kind: 'CancelRecording' });
  }, [run, recording]);

  return {
    cancelRecording,
    ...snapshot,
    startRecording,
    stopRecording,
  };
}
