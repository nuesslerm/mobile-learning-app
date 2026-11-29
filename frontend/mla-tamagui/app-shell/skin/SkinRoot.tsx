import { ActiveSkinThemeProvider, SkinProvider } from '@lib/skin';
import { ThemeProvider, skin } from '@lib/skin/ui';
import type { ReactNode } from 'react';

/** Provides the build's skin to every screen. The skin is chosen when the app is built (EXPO_PUBLIC_SKIN): the bundler resolves `@lib/skin/ui` to it. */
export function SkinRoot({ children }: { children: ReactNode }) {
  return (
    <ActiveSkinThemeProvider value={ThemeProvider}>
      <SkinProvider value={skin}>{children}</SkinProvider>
    </ActiveSkinThemeProvider>
  );
}
