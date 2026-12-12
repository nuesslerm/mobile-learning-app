import type { ScreenHeaderProps } from '@lib/skin';
import { useNavigation, usePathname } from 'expo-router';
import { useCallback, useMemo } from 'react';

import { DESTINATIONS } from '../AppDrawerContent';

const TOP_LEVEL: ReadonlySet<string> = new Set(DESTINATIONS.map((d) => d.href));

type Nav = {
  getParent?: () => Nav | undefined;
  getState?: () => { type?: string; index?: number } | undefined;
  dispatch: (action: { type: string }) => void;
};

function drawerAbove(start: Nav | undefined): Nav | undefined {
  for (let nav = start; nav; nav = nav.getParent?.()) if (nav.getState?.()?.type === 'drawer') return nav;
  return undefined;
}

/** A screen is a root only when every stack between it and the drawer sits at its first screen: a push can open a fresh nested stack at index 0. */
function everyStackAtRoot(start: Nav | undefined): boolean {
  for (let nav = start; nav; nav = nav.getParent?.()) {
    const state = nav.getState?.();
    if (state?.type === 'drawer') return true;
    if (state?.type === 'stack' && (state.index ?? 0) > 0) return false;
  }
  return true;
}

/** The function that opens the drawer for a root screen under it, and nothing on a pushed screen or outside a drawer. */
export function useDrawerOpener(): (() => void) | undefined {
  const navigation = useNavigation() as unknown as Nav;
  const drawer = drawerAbove(navigation);
  const root = drawer !== undefined && everyStackAtRoot(navigation);
  return useMemo(() => (root ? () => drawer.dispatch({ type: 'OPEN_DRAWER' }) : undefined), [root, drawer]);
}

/** A screen with nothing to go back to and a drawer above it gets the drawer button in the top left; a screen that can go back keeps its back arrow. */
export function useLeadingControl<P extends Pick<ScreenHeaderProps, 'onBack' | 'leading'>>(props: P): P {
  const navigation = useNavigation() as unknown as Nav;
  const pathname = usePathname();
  const drawer = drawerAbove(navigation);
  // A pushed screen can read a stale nested stack state at index 0, so only a drawer destination's own path counts as top level.
  const root = drawer !== undefined && TOP_LEVEL.has(pathname) && everyStackAtRoot(navigation);
  const open = useCallback(() => drawer?.dispatch({ type: 'OPEN_DRAWER' }), [drawer]);
  return useMemo(() => (root ? { ...props, leading: 'drawer' as const, onBack: open } : props), [root, props, open]);
}
