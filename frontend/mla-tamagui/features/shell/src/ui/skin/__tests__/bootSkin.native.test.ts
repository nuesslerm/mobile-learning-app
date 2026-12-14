import { expect, it, vi } from 'vitest';

import { persistNativeSkin, resolveNativeBootSkin } from '../bootSkin.native';

vi.mock('expo-file-system', () => ({}));

it('Given a new native skin, when it is saved, then the next launch can read it', async () => {
  let saved: string | null = null;

  await persistNativeSkin('shadcn', {
    writeText: async (skin) => { saved = skin; },
  });

  expect(resolveNativeBootSkin({ readTextSync: () => saved })).toBe('shadcn');
});

it('Given a failed native skin write, when switching skins, then the caller gets the error', async () => {
  const error = new Error('Storage unavailable');

  await expect(persistNativeSkin('orca', {
    writeText: vi.fn().mockRejectedValue(error),
  })).rejects.toBe(error);
});
