import { useOpenSheetStore } from '@lib/navigation';
import { ActiveSkinThemeProvider, SheetPresenceProvider, SkinProvider, setBootSkin, type SheetPresence } from '@lib/skin';
import { ThemeProvider, skin, skinName } from '@lib/skin/ui';
import type { ReactNode } from 'react';

setBootSkin(skinName);

// A skin's own sheet tells the shell's store it is up, as the design system's sheet does itself.
const sheetPresence: SheetPresence = {
  open: () => useOpenSheetStore.getState().open(),
  close: () => useOpenSheetStore.getState().close(),
  useAnyOpen: () => useOpenSheetStore((state) => state.count > 0),
};

/** Provides the build's skin to every screen. The skin is chosen when the app is built (EXPO_PUBLIC_SKIN): the bundler resolves `@lib/skin/ui` to it. */
export function SkinRoot({ children }: { children: ReactNode }) {
  return (
    <ActiveSkinThemeProvider value={ThemeProvider}>
      <SheetPresenceProvider value={sheetPresence}>
        <SkinProvider value={skin}>{children}</SkinProvider>
      </SheetPresenceProvider>
    </ActiveSkinThemeProvider>
  );
}
