import type { ScreenHeaderProps } from '@lib/skin';
import { useNavigation } from 'expo-router';
import { useCallback, useMemo } from 'react';

type Nav = {
  getParent?: () => Nav | undefined;
  getState?: () => { type?: string; index?: number } | undefined;
  dispatch: (action: { type: string }) => void;
};

function drawerAbove(start: Nav | undefined): Nav | undefined {
  for (let nav = start; nav; nav = nav.getParent?.()) if (nav.getState?.()?.type === 'drawer') return nav;
  return undefined;
}

function stackIndex(start: Nav | undefined): number {
  for (let nav = start; nav; nav = nav.getParent?.()) {
    const state = nav.getState?.();
    if (state?.type === 'stack') return state.index ?? 0;
  }
  return 0;
}

/** The function that opens the drawer for a root screen under it, and nothing on a pushed screen or outside a drawer. */
export function useDrawerOpener(): (() => void) | undefined {
  const navigation = useNavigation() as unknown as Nav;
  const drawer = drawerAbove(navigation);
  const root = drawer !== undefined && stackIndex(navigation) === 0;
  return useMemo(() => (root ? () => drawer.dispatch({ type: 'OPEN_DRAWER' }) : undefined), [root, drawer]);
}

/** A screen with nothing to go back to and a drawer above it gets the drawer button in the top left; a screen that can go back keeps its back arrow. */
export function useLeadingControl<P extends Pick<ScreenHeaderProps, 'onBack' | 'leading'>>(props: P): P {
  const navigation = useNavigation() as unknown as Nav;
  const drawer = drawerAbove(navigation);
  const root = drawer !== undefined && stackIndex(navigation) === 0;
  const open = useCallback(() => drawer?.dispatch({ type: 'OPEN_DRAWER' }), [drawer]);
  return useMemo(() => (root ? { ...props, leading: 'drawer' as const, onBack: open } : props), [root, props, open]);
}
