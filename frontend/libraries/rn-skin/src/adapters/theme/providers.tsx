import { SkinThemeProvider } from '@lib/skin';
import { useEffect, useMemo, type ReactNode } from 'react';
import { Appearance, Platform } from 'react-native';

import { rnThemeFor, useRnScheme } from './palette';

export function RnThemeProvider({ children }: { children: ReactNode }) {
  const scheme = useRnScheme();
  // Native chrome (status bar, alerts) follows the pick, not the device.
  useEffect(() => {
    if (Platform.OS === 'ios') Appearance.setColorScheme(scheme);
  }, [scheme]);
  const theme = useMemo(() => rnThemeFor(scheme), [scheme]);
  return <SkinThemeProvider value={theme}>{children}</SkinThemeProvider>;
}

/** Nothing sits around the whole app: the theme is mounted where a subtree's appearance is known. */
export function RnRootProvider({ children }: { children: ReactNode }) {
  return children;
}
