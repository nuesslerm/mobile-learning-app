import { useOpenSheetStore } from '@lib/navigation';
import { ActiveSkinThemeProvider, SheetPresenceProvider, SkinProvider, setBootSkin, useSkinSelection, type SheetPresence } from '@lib/skin';
import { ThemeProvider, skin, skinName } from '@lib/skin/ui';
import type { ReactNode } from 'react';

import { LAB_SKINS } from './labSkins';

setBootSkin(skinName);

// A skin's own sheet tells the shell's store it is up, as the design system's sheet does itself.
const sheetPresence: SheetPresence = {
  open: () => useOpenSheetStore.getState().open(),
  close: () => useOpenSheetStore.getState().close(),
  useAnyOpen: () => useOpenSheetStore((state) => state.count > 0),
};

export function SkinRoot({ children }: { children: ReactNode }) {
  const selection = useSkinSelection();
  return (
    <ActiveSkinThemeProvider value={ThemeProvider}>
      <SheetPresenceProvider value={sheetPresence}>
        <SkinProvider value={LAB_SKINS?.[selection].skin ?? skin}>{children}</SkinProvider>
      </SheetPresenceProvider>
    </ActiveSkinThemeProvider>
  );
}
