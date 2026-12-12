import {
  SkinThemeProvider,
  useAppearancePreference,
  useHydratedColorScheme,
} from '@lib/skin';
import { CompactSchemeProvider, compactColors } from '@lib/tamagui-design-system';
import { Theme, useTheme } from '@lib/tamagui-design-system/primitives';
import {
  getDefaultTheme,
  getPresetThemeById,
  resolveActiveThemeName,
  usePresetThemeStore,
} from '@lib/tamagui-design-system/theme';
import { useMemo, type ReactNode } from 'react';

import { agentThemeFrom } from '../../core/agentTheme';

function SkinThemeBridge({ scheme, appearanceName, children }: { scheme: 'light' | 'dark'; appearanceName: string; children: ReactNode }) {
  const theme = useTheme();
  const value = useMemo(
    () => agentThemeFrom((name) => theme[name]?.val as string | undefined, scheme, appearanceName, compactColors[scheme]),
    [theme, scheme, appearanceName]
  );
  return <SkinThemeProvider value={value}>{children}</SkinThemeProvider>;
}

/** The app's own theme, in the light or dark mode the agent's Appearance setting asks for. */
export function TamaguiThemeProvider({ children }: { children: ReactNode }) {
  const { preference } = useAppearancePreference();
  const activeThemeId = usePresetThemeStore((state) => state.activeThemeId);
  const themeMode = usePresetThemeStore((state) => state.themeMode);
  const system = useHydratedColorScheme() === 'dark' ? 'dark' : 'light';
  const name = resolveActiveThemeName(
    activeThemeId,
    preference === 'system' ? themeMode : preference,
    system
  );
  const resolvedScheme = name.endsWith('_dark') ? 'dark' : 'light';
  return (
    <Theme name={name}>
      <CompactSchemeProvider value={resolvedScheme}>
        <SkinThemeBridge scheme={resolvedScheme} appearanceName={((activeThemeId && getPresetThemeById(activeThemeId)) || getDefaultTheme()).name}>
          {children}
        </SkinThemeBridge>
      </CompactSchemeProvider>
    </Theme>
  );
}
