import { ActiveSkinThemeProvider, SkinProvider, SkinThemeBoundary } from '@lib/skin';
import { ThemeProvider, skin } from '@lib/skin/ui';
import type { ReactNode } from 'react';

/** Stands in for the app root in this feature's tests: the skin the build chooses, as the root provides it. */
export function SkinHarness({ children }: { children: ReactNode }) {
  return (
    <ActiveSkinThemeProvider value={ThemeProvider}>
      <SkinProvider value={skin}>
        <SkinThemeBoundary>{children}</SkinThemeBoundary>
      </SkinProvider>
    </ActiveSkinThemeProvider>
  );
}
