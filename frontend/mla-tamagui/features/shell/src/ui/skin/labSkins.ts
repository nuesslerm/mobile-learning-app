import { markRoot, markRoots, type Skin, type SkinId } from '@lib/skin';
import { OrcaRootProvider, OrcaThemeProvider, orcaSkin } from '@lib/orca-skin';
import * as orcaLayout from '@lib/orca-skin/layout';
import * as orcaUi from '@lib/orca-skin/ui';
import { RnRootProvider, RnThemeProvider, rnSkin } from '@lib/rn-skin';
import * as rnLayout from '@lib/rn-skin/layout';
import * as rnUi from '@lib/rn-skin/ui';
import { ShadcnRootProvider, ShadcnThemeProvider, shadcnSkin } from '@lib/shadcn-skin';
import * as shadcnLayout from '@lib/shadcn-skin/layout';
import * as shadcnUi from '@lib/shadcn-skin/ui';
import { TamaguiRootProvider, TamaguiThemeProvider, tamaguiSkin } from '@lib/tamagui-skin';
import * as tamaguiLayout from '@lib/tamagui-skin/layout';
import * as tamaguiUi from '@lib/tamagui-skin/ui';
import type { ComponentType, ReactNode } from 'react';

export { OrcaNativeAppearance, useOrcaSkinTheme } from '@lib/orca-skin';
export { useOrcaBoxStyle } from '@lib/orca-skin/layout';
export { useRnSkinTheme } from '@lib/rn-skin';
export { useRnBoxStyle } from '@lib/rn-skin/layout';
export { useShadcnSkinTheme } from '@lib/shadcn-skin';
export { useShadcnBoxStyle } from '@lib/shadcn-skin/layout';

export interface SkinEntry {
  skin: Skin;
  Theme: ComponentType<{ children: ReactNode }>;
  Root: ComponentType<{ children: ReactNode }>;
}

export interface SkinBundle extends SkinEntry {
  ui: typeof tamaguiUi | typeof orcaUi | typeof rnUi | typeof shadcnUi;
  layout: typeof tamaguiLayout | typeof orcaLayout | typeof rnLayout | typeof shadcnLayout;
}

// Only the device lab's web export marks component roots: `wf browser layers` reads them to find a component's box in a screen.
const MARK_ROOTS = process.env.EXPO_PUBLIC_DEVICE_LAB === '1';
const lab = (skin: Skin) => (MARK_ROOTS ? markRoots(skin) : skin);

export const labRoot: typeof markRoot = (name, component) => (MARK_ROOTS ? markRoot(name, component) : component);

/** All four skins, compiled only in dev and EXPO_PUBLIC_DEVICE_LAB=1 builds. Production release builds resolve to labSkins.empty.ts. */
export const LAB_SKINS: Record<SkinId, SkinEntry> | null = {
  tamagui: { skin: lab(tamaguiSkin), Theme: TamaguiThemeProvider, Root: TamaguiRootProvider },
  orca: { skin: lab(orcaSkin), Theme: OrcaThemeProvider, Root: OrcaRootProvider },
  rn: { skin: lab(rnSkin), Theme: RnThemeProvider, Root: RnRootProvider },
  shadcn: { skin: lab(shadcnSkin), Theme: ShadcnThemeProvider, Root: ShadcnRootProvider },
};

export const SKIN_BUNDLES = LAB_SKINS
  ? {
      tamagui: { ...LAB_SKINS.tamagui, ui: tamaguiUi, layout: tamaguiLayout },
      orca: { ...LAB_SKINS.orca, ui: orcaUi, layout: orcaLayout },
      rn: { ...LAB_SKINS.rn, ui: rnUi, layout: rnLayout },
      shadcn: { ...LAB_SKINS.shadcn, ui: shadcnUi, layout: shadcnLayout },
    } satisfies Record<SkinId, SkinBundle>
  : null;
