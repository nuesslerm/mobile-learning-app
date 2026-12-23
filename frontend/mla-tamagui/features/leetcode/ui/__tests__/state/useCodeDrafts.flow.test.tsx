import { DependencyOverridesProvider } from '@lib/app-di';
import { act, renderHook, waitFor } from '@lib/flow-test-harness';
import type { ReactNode } from 'react';
import { describe, expect, it } from 'vitest';

import { LeetCodeLiveContainer } from '../../../di/LeetCodeContainer';
import { useCodeDrafts } from '../../../state/editor/useCodeDrafts';

const languages = ['python3'];

describe('code drafts', () => {
  it('given a save is still writing, when a second save arrives, then the newer text is shown immediately and persists last', async () => {
    let saved: string | null = 'starter';
    const writes: { code: string | null; finish: () => void }[] = [];
    const codeDrafts = {
      read: async () => saved,
      write: (_problemId: string, _language: string, code: string | null) => new Promise<void>((resolve) => {
        writes.push({ code, finish: () => { saved = code; resolve(); } });
      }),
    };
    function Wrapper({ children }: { children: ReactNode }) {
      return (
        <DependencyOverridesProvider overrides={{ leetcode: { codeDrafts } }}>
          <LeetCodeLiveContainer>{children}</LeetCodeLiveContainer>
        </DependencyOverridesProvider>
      );
    }
    const { result } = renderHook(() => useCodeDrafts('two-sum', languages), { wrapper: Wrapper });
    await waitFor(() => expect(result.current.session?.read('python3')).toBe('starter'));

    await act(async () => {
      result.current.session?.save('python3', 'first');
      result.current.session?.save('python3', 'second');
    });

    expect(result.current.session?.read('python3')).toBe('second');
    expect(result.current.session?.status('python3')).toBe('saving');
    expect(writes.map(({ code }) => code)).toEqual(['first']);

    await act(async () => writes[0]?.finish());
    await waitFor(() => expect(writes.map(({ code }) => code)).toEqual(['first', 'second']));
    expect(result.current.session?.status('python3')).toBe('saving');
    await act(async () => writes[1]?.finish());

    await waitFor(() => expect(result.current.session?.status('python3')).toBe('saved'));
    expect(saved).toBe('second');
  });
});
