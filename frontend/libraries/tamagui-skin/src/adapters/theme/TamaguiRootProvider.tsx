import { useHydratedColorScheme } from '@lib/skin';
import { TamaguiProvider, Theme } from '@lib/tamagui-design-system/primitives';
import { resolveActiveThemeName, tamaguiConfig, usePresetThemeStore } from '@lib/tamagui-design-system/theme';
import type { ReactNode } from 'react';

/** Tamagui around the whole app, in the theme the person picked. */
export function TamaguiRootProvider({ children }: { children: ReactNode }) {
  const scheme = useHydratedColorScheme();
  const activeThemeId = usePresetThemeStore((state) => state.activeThemeId);
  const themeMode = usePresetThemeStore((state) => state.themeMode);
  const themeName = resolveActiveThemeName(activeThemeId, themeMode, scheme === 'dark' ? 'dark' : 'light');
  return (
    // defaultTheme is required: without it Tamagui throws "Can't find Tamagui configuration" when a theme resolves late
    <TamaguiProvider config={tamaguiConfig} defaultTheme={themeName}>
      <Theme name={themeName}>{children}</Theme>
    </TamaguiProvider>
  );
}
