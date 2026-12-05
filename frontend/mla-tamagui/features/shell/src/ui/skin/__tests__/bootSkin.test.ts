import { describe, expect, it, vi } from 'vitest';

import {
  BOOT_SKIN_STORAGE_KEY,
  parseSkinId,
  persistAndReloadWebSkin,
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

  it('persists new selection and calls reload', () => {
    const writeStorage = vi.fn();
    const reload = vi.fn();

    persistAndReloadWebSkin('orca', { writeStorage, reload });

    expect(writeStorage).toHaveBeenCalledWith(BOOT_SKIN_STORAGE_KEY, 'orca');
    expect(reload).toHaveBeenCalledTimes(1);
  });
});
