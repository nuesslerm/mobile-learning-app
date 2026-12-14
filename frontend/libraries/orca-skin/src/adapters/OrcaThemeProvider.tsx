import { useLifetime } from '@lib/effects';
import { SkinThemeProvider } from '@lib/skin';
import { useMemo, type ReactNode } from 'react';
import { Appearance, Platform, useColorScheme } from 'react-native';
import { useOrcaScheme } from './appearance';
import { useChatPalette } from './chatPalette';
import { tabPalettes } from './tabPalette';

export function useOrcaSkinTheme() {
  const scheme = useOrcaScheme();
  const colors = useChatPalette();
  const tabs = tabPalettes[useColorScheme() === 'dark' ? 'dark' : 'light'];
  return useMemo(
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
}

function SetNativeScheme({ scheme }: { scheme: 'light' | 'dark' }) {
  useLifetime(() => { Appearance.setColorScheme(scheme); });
  return null;
}

export function OrcaNativeAppearance({ scheme }: { scheme: 'light' | 'dark' }) {
  return Platform.OS === 'ios' ? <SetNativeScheme key={scheme} scheme={scheme} /> : null;
}

export function OrcaThemeProvider({ children }: { children: ReactNode }) {
  const theme = useOrcaSkinTheme();
  return <SkinThemeProvider value={theme}><OrcaNativeAppearance scheme={theme.scheme} />{children}</SkinThemeProvider>;
}
