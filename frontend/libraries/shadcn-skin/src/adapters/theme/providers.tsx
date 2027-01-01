import { SkinThemeProvider, type SkinTheme } from '@lib/skin';
import { useMemo, type ReactNode } from 'react';

import { shadcnThemeFor, useShadcnScheme } from './palette';

export function useShadcnSkinTheme(): SkinTheme {
  const scheme = useShadcnScheme();
  return useMemo(() => shadcnThemeFor(scheme), [scheme]);
}

export function ShadcnThemeProvider({ children }: { children: ReactNode }) {
  return <SkinThemeProvider value={useShadcnSkinTheme()}>{children}</SkinThemeProvider>;
}

/** Nothing sits around the whole app: the theme is mounted where a subtree's appearance is known. */
export function ShadcnRootProvider({ children }: { children: ReactNode }) {
  return children;
}
