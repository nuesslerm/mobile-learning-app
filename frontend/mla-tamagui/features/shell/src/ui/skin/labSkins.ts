import type { Skin, SkinId } from '@lib/skin';
import { OrcaRootProvider, OrcaThemeProvider, orcaSkin } from '@lib/orca-skin';
import * as orcaLayout from '@lib/orca-skin/layout';
import * as orcaUi from '@lib/orca-skin/ui';
import { TamaguiRootProvider, TamaguiThemeProvider, tamaguiSkin } from '@lib/tamagui-skin';
import * as tamaguiLayout from '@lib/tamagui-skin/layout';
import * as tamaguiUi from '@lib/tamagui-skin/ui';
import type { ComponentType, ReactNode } from 'react';

export interface SkinEntry {
  skin: Skin;
  Theme: ComponentType<{ children: ReactNode }>;
  Root: ComponentType<{ children: ReactNode }>;
}

export interface SkinBundle extends SkinEntry {
  ui: typeof tamaguiUi | typeof orcaUi;
  layout: typeof tamaguiLayout | typeof orcaLayout;
}

/** Both skins, compiled only in dev and EXPO_PUBLIC_DEVICE_LAB=1 builds. Production release builds resolve to labSkins.empty.ts. */
export const LAB_SKINS: Record<SkinId, SkinEntry> | null = {
  tamagui: { skin: tamaguiSkin, Theme: TamaguiThemeProvider, Root: TamaguiRootProvider },
  orca: { skin: orcaSkin, Theme: OrcaThemeProvider, Root: OrcaRootProvider },
};

export const SKIN_BUNDLES: Record<SkinId, SkinBundle> | null = LAB_SKINS
  ? {
      tamagui: { ...LAB_SKINS.tamagui, ui: tamaguiUi, layout: tamaguiLayout },
      orca: { ...LAB_SKINS.orca, ui: orcaUi, layout: orcaLayout },
    }
  : null;
