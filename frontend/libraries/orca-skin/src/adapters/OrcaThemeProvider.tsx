import { SkinThemeProvider } from '@lib/skin';
import { useEffect, useMemo, type ReactNode } from 'react';
import { Appearance, Platform, useColorScheme } from 'react-native';
import { useOrcaScheme } from './appearance';
import { useChatPalette } from './chatPalette';
import { tabPalettes } from './tabPalette';

export function OrcaThemeProvider({ children }: { children: ReactNode }) {
  const scheme = useOrcaScheme();
  const colors = useChatPalette();
  // Native chrome (status bar, alerts) must follow the pick, not the device.
  useEffect(() => {
    if (Platform.OS === 'ios') Appearance.setColorScheme(scheme);
  }, [scheme]);
  const tabs = tabPalettes[useColorScheme() === 'dark' ? 'dark' : 'light'];
  const theme = useMemo(
    () => ({
      scheme,
      appearanceName: 'Orca',
      colors,
      tabs,
      compact: {
        background: colors.bgBase,
        surface: colors.bgPanel,
        raised: colors.bgRaised,
        line: colors.borderSubtle,
        foreground: colors.textPrimary,
        muted: colors.textMuted,
        green: colors.statusGreen,
        gold: colors.statusAmber,
        red: colors.statusRed,
      },
    }),
    [scheme, colors, tabs]
  );
  return <SkinThemeProvider value={theme}>{children}</SkinThemeProvider>;
}
