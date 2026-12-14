import { useLifetime } from '@lib/effects';
import { SkinThemeProvider } from '@lib/skin';
import { useMemo, type ReactNode } from 'react';
import { Appearance, Platform } from 'react-native';

import { rnThemeFor, useRnScheme } from './palette';

// Native chrome (status bar, alerts) follows the pick, not the device.
function SetNativeScheme({ scheme }: { scheme: 'light' | 'dark' }) {
  useLifetime(() => { Appearance.setColorScheme(scheme); });
  return null;
}

export function RnThemeProvider({ children }: { children: ReactNode }) {
  const scheme = useRnScheme();
  const theme = useMemo(() => rnThemeFor(scheme), [scheme]);
  return <SkinThemeProvider value={theme}>{Platform.OS === 'ios' && <SetNativeScheme key={scheme} scheme={scheme} />}{children}</SkinThemeProvider>;
}

/** Nothing sits around the whole app: the theme is mounted where a subtree's appearance is known. */
export function RnRootProvider({ children }: { children: ReactNode }) {
  return children;
}
