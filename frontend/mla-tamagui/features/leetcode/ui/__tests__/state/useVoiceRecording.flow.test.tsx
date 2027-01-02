import { DependencyOverridesProvider } from '@lib/app-di';
import { act, createFakeAudioRecorder, renderHook } from '@lib/flow-test-harness';
import type { ReactNode } from 'react';
import { describe, expect, it } from 'vitest';

import { LeetCodeLiveContainer } from '../../../di/LeetCodeContainer';
import { useVoiceRecording } from '../../../state/useVoiceRecording';

describe('voice recording', () => {
  it('given an active recording, when the recorder sends meter readings and stops, then the waveform shows the last fourteen levels and clears', async () => {
    const levels = Array.from({ length: 16 }, (_, index) => index / 16);
    const audio = createFakeAudioRecorder({ levels });
    function Wrapper({ children }: { children: ReactNode }) {
      return (
        <DependencyOverridesProvider overrides={{ leetcode: { audio } }}>
          <LeetCodeLiveContainer>{children}</LeetCodeLiveContainer>
        </DependencyOverridesProvider>
      );
    }
    const { result } = renderHook(useVoiceRecording, { wrapper: Wrapper });

    await act(async () => { await result.current.startRecording(); });
    expect(result.current.isRecording).toBe(true);
    expect(result.current.amplitudes).toEqual(levels.slice(-14));

    await act(async () => { await audio.stop(); });
    expect(result.current.isRecording).toBe(false);
    expect(result.current.amplitudes).toEqual([]);
  });
});
