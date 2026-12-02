import { describe, expect, it, vi } from 'vitest';

vi.mock('@lib/skin', () => ({ useAppearancePreference: () => ({ preference: 'system', select: () => undefined }) }));
vi.mock('react-native', () => ({ Appearance: { getColorScheme: () => 'light', addChangeListener: () => ({ remove: () => undefined }) }, Platform: { OS: 'ios' }, useColorScheme: () => 'light' }));

import { homePalettes } from '../appearance';

describe('home palettes', () => {
  it('given the light and dark palettes, when compared, then both define the same color names and differ in the base', () => {
    expect(Object.keys(homePalettes.light).sort()).toEqual(Object.keys(homePalettes.dark).sort());
    expect(homePalettes.light.bgBase).not.toBe(homePalettes.dark.bgBase);
  });
});
