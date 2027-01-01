import * as orca from '@lib/orca-skin';
import * as rn from '@lib/rn-skin';
import * as shadcn from '@lib/shadcn-skin';
import * as tamagui from '@lib/tamagui-skin';
import * as contract from '@lib/skin';
import { AppearancePreferenceContextProvider } from '@lib/skin';
import { renderHook } from '@lib/flow-test-harness';
import { createElement, type ReactNode } from 'react';
import { describe, expect, it } from 'vitest';

import { useOrcaScheme } from '../../../../../libraries/orca-skin/src/adapters/appearance';
import { useRnScheme } from '../../../../../libraries/rn-skin/src/adapters/theme/palette';
import { useShadcnScheme } from '../../../../../libraries/shadcn-skin/src/adapters/theme/palette';

const orcaEntries: Record<string, unknown> = { ...orca.orcaSkin };
const tamaguiEntries: Record<string, unknown> = { ...tamagui.tamaguiSkin };
// A member the contract package implements once for every skin is shared, not borrowed from another skin.
const shared = (component: unknown) => Object.values(contract).includes(component as never);
const SKINS = {
  orca: { entries: orcaEntries, exports: Object.keys(orca) },
  tamagui: { entries: tamaguiEntries, exports: Object.keys(tamagui) },
  rn: { entries: { ...rn.rnSkin } as Record<string, unknown>, exports: Object.keys(rn) },
  shadcn: { entries: { ...shadcn.shadcnSkin } as Record<string, unknown>, exports: Object.keys(shadcn) },
};

// What `rn` and `shadcn` still take from Orca (issue #134). This list only shrinks: a group written for a skin leaves it, and an empty list is the finish.
const STILL_ORCAS: Record<'rn' | 'shadcn', string[]> = {
  rn: [],
  shadcn: [],
};

describe('The four skins', () => {
  it('Given a skin package, when it is imported, then it exposes its skin, its root provider, its theme provider, the theme hook of the build with the skin picker, and nothing else', () => {
    expect(SKINS.orca.exports).toEqual(expect.arrayContaining(['OrcaRootProvider', 'OrcaThemeProvider', 'orcaSkin']));
    expect(SKINS.tamagui.exports.sort()).toEqual(['TamaguiRootProvider', 'TamaguiThemeProvider', 'tamaguiSkin']);
    expect(SKINS.rn.exports.sort()).toEqual(['RnRootProvider', 'RnThemeProvider', 'rnSkin', 'useRnSkinTheme']);
    expect(SKINS.shadcn.exports.sort()).toEqual(['ShadcnRootProvider', 'ShadcnThemeProvider', 'shadcnSkin', 'useShadcnSkinTheme']);
  });

  it('Given the four skins, when their entries are listed, then each implements every entry of the contract', () => {
    const entries = Object.keys(orca.orcaSkin).sort();

    for (const skin of Object.values(SKINS)) {
      expect(Object.keys(skin.entries).sort()).toEqual(entries);
      expect(entries.filter((entry) => typeof skin.entries[entry] !== 'function' && typeof skin.entries[entry] !== 'object')).toEqual([]);
    }
  });

  it('Given the Tamagui skin, when its entries are compared with the Orca skin, then it borrows none', () => {
    const borrowed = Object.entries(tamaguiEntries)
      .filter(([entry, component]) => component === orcaEntries[entry] && !shared(component))
      .map(([entry]) => entry)
      .sort();

    expect(borrowed).toEqual([]);
  });

  it.each(['rn', 'shadcn'] as const)('Given the %s skin, when its entries are compared with Orca and Tamagui, then it borrows only what is still listed', (name) => {
    const entries = SKINS[name].entries;
    const borrowed = Object.keys(entries)
      .filter((entry) => !shared(entries[entry]) && (entries[entry] === orcaEntries[entry] || entries[entry] === tamaguiEntries[entry]))
      .sort();

    expect(borrowed).toEqual([...STILL_ORCAS[name]].sort());
  });
});

describe('The dark default on a phone whose system is light', () => {
  const schemes = { orca: useOrcaScheme, rn: useRnScheme, shadcn: useShadcnScheme };
  const withPreference = (preference: 'system' | 'light' | 'dark') => ({ children }: { children: ReactNode }) =>
    createElement(AppearancePreferenceContextProvider, { value: { preference, select: () => undefined } }, children);

  it.each(Object.entries(schemes))('Given a light device and no stored choice, when the %s skin resolves its scheme, then it is dark', (_name, useScheme) => {
    const { result } = renderHook(() => useScheme());

    expect(result.current).toBe('dark');
  });

  it.each(Object.entries(schemes))('Given a light device, when the %s skin is told to follow the system, then it is light', (_name, useScheme) => {
    const { result } = renderHook(() => useScheme(), { wrapper: withPreference('system') });

    expect(result.current).toBe('light');
  });
});
