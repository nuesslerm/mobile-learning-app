import { describe, expect, it, vi } from 'vitest';

import {
  BOOT_SKIN_STORAGE_KEY,
  parseSkinId,
  persistWebSkin,
  resolveWebBootSkin,
} from '../bootSkin';

describe('bootSkin', () => {
  it('parses only supported skin identifiers', () => {
    expect(parseSkinId('tamagui')).toBe('tamagui');
    expect(parseSkinId('orca')).toBe('orca');
    expect(parseSkinId('unknown')).toBeNull();
    expect(parseSkinId(null)).toBeNull();
  });

  it('prefers URL search param over storage and default', () => {
    const readStorage = vi.fn(() => 'tamagui');
    expect(resolveWebBootSkin({ search: '?skin=orca', readStorage, defaultSkin: 'tamagui' })).toBe('orca');
  });

  it('uses persisted storage when URL has no skin param', () => {
    const readStorage = vi.fn((key: string) => (key === BOOT_SKIN_STORAGE_KEY ? 'orca' : null));
    expect(resolveWebBootSkin({ search: '', readStorage, defaultSkin: 'tamagui' })).toBe('orca');
  });

  it('falls back to defaultSkin when storage throws or is empty', () => {
    expect(
      resolveWebBootSkin({
        search: '',
        readStorage: () => {
          throw new Error('denied');
        },
        defaultSkin: 'orca',
      })
    ).toBe('orca');
  });

  it('Given a new selection, when it is saved, then the next page load reads it', () => {
    const storage = new Map<string, string>();

    persistWebSkin('orca', { writeStorage: (key, value) => storage.set(key, value) });

    expect(resolveWebBootSkin({ search: '', readStorage: (key) => storage.get(key) ?? null })).toBe('orca');
  });
});
