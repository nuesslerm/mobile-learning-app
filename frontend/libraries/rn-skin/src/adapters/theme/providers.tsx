import { SkinThemeProvider, type SkinTheme } from '@lib/skin';
import { useMemo, type ReactNode } from 'react';

import { rnThemeFor, useRnScheme } from './palette';

export function useRnSkinTheme(): SkinTheme {
  const scheme = useRnScheme();
  return useMemo(() => rnThemeFor(scheme), [scheme]);
}

export function RnThemeProvider({ children }: { children: ReactNode }) {
  return <SkinThemeProvider value={useRnSkinTheme()}>{children}</SkinThemeProvider>;
}

/** Nothing sits around the whole app: the theme is mounted where a subtree's appearance is known. */
export function RnRootProvider({ children }: { children: ReactNode }) {
  return children;
}
