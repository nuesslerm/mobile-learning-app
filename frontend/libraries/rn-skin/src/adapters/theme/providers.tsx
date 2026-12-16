import { SkinThemeProvider } from '@lib/skin';
import { useMemo, type ReactNode } from 'react';

import { rnThemeFor, useRnScheme } from './palette';

export function RnThemeProvider({ children }: { children: ReactNode }) {
  const scheme = useRnScheme();
  const theme = useMemo(() => rnThemeFor(scheme), [scheme]);
  return <SkinThemeProvider value={theme}>{children}</SkinThemeProvider>;
}

/** Nothing sits around the whole app: the theme is mounted where a subtree's appearance is known. */
export function RnRootProvider({ children }: { children: ReactNode }) {
  return children;
}
