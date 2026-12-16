import { SkinThemeProvider } from '@lib/skin';
import { useMemo, type ReactNode } from 'react';

import { shadcnThemeFor, useShadcnScheme } from './palette';

export function ShadcnThemeProvider({ children }: { children: ReactNode }) {
  const scheme = useShadcnScheme();
  const theme = useMemo(() => shadcnThemeFor(scheme), [scheme]);
  return <SkinThemeProvider value={theme}>{children}</SkinThemeProvider>;
}

/** Nothing sits around the whole app: the theme is mounted where a subtree's appearance is known. */
export function ShadcnRootProvider({ children }: { children: ReactNode }) {
  return children;
}
