import { renderHook, waitFor } from '@lib/flow-test-harness';
import { createJSONStorage } from 'zustand/middleware';
import { expect, it, vi } from 'vitest';

it('Given progress saved on the device, when the first screen reads the store, then the saved progress arrives, and not before', async () => {
  vi.resetModules();
  const { useTamilProgressStore } = await import('../../../state/tamilProgressStore');
  const saved = { state: { characters: { 'uyir-a': { mastery: 2, attempts: 3, lastPracticedAt: 1 } }, totalAttempts: 3 }, version: 1 };
  const getItem = vi.fn(async () => JSON.stringify(saved));
  useTamilProgressStore.persist.setOptions({ storage: createJSONStorage(() => ({ getItem, setItem: async () => {}, removeItem: async () => {} })) });
  expect(getItem).not.toHaveBeenCalled();

  const first = renderHook(() => useTamilProgressStore((state) => state.totalAttempts));
  await waitFor(() => expect(first.result.current).toBe(3));
  renderHook(() => useTamilProgressStore((state) => state.totalAttempts));
  expect(getItem).toHaveBeenCalledTimes(1);
});
