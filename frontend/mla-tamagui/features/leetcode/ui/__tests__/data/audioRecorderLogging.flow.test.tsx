import { act, FlowProviders, renderHook } from '@lib/flow-test-harness';
import { DependencyOverridesProvider } from '@lib/app-di';
import type { ReactNode } from 'react';
import { describe, expect, it, vi } from 'vitest';

import {
  ExpoAudioRecorderProvider,
  useExpoAudioRecordingPort,
} from '../../../data/ExpoAudioRecorderAdapter';
import { forgetLoggedLines, loggedLines } from '../../../../../tests/flow/loggedLines';

function Wrapper({ children }: { children: ReactNode }) {
  return (
    <FlowProviders>
      <DependencyOverridesProvider overrides={{}}>
        <ExpoAudioRecorderProvider>{children}</ExpoAudioRecorderProvider>
      </DependencyOverridesProvider>
    </FlowProviders>
  );
}

describe('Audio recorder adapter logging', () => {
  it('given the mic permission is asked, when the answer arrives, then the session logs the verdict', async () => {
    // Given a recorder adapter and an empty log
    const { result } = renderHook(() => useExpoAudioRecordingPort(), { wrapper: Wrapper });
    await forgetLoggedLines();

    // When the permission is requested
    await act(async () => {
      await result.current.requestPermission();
    });

    // Then one info line names the permission event with the granted verdict
    const lines = await loggedLines('audio.recorder.permission');
    expect(lines.map((line) => line.level)).toEqual(['info']);
    expect(lines[0]?.context).toMatchObject({ granted: true });
  });
  it('given the recorder is running, when a metering tick arrives, then the audio port reports one measured level and stops polling without subscribers', async () => {
    vi.useFakeTimers({ toFake: ['Date', 'setInterval', 'clearInterval'] });
    try {
      const { result } = renderHook(() => useExpoAudioRecordingPort(), { wrapper: Wrapper });
      const snapshots: { durationMs: number; level: number }[] = [];
      const unsubscribe = result.current.subscribe((snapshot) => snapshots.push(snapshot));
      await act(async () => { await result.current.start(); });

      await act(async () => { await vi.advanceTimersByTimeAsync(100); });

      expect(snapshots.at(-1)).toMatchObject({ durationMs: 100, level: 0.5 });
      unsubscribe();
      expect(vi.getTimerCount()).toBe(0);
      await act(async () => { await result.current.stop(); });
    } finally {
      vi.clearAllTimers();
      vi.useRealTimers();
    }
  });
});
