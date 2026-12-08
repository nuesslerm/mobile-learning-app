import type { ScreenHeaderProps } from '@lib/skin';
import { useNavigation } from 'expo-router';
import { useCallback, useMemo } from 'react';

type Nav = {
  getParent?: () => Nav | undefined;
  getState?: () => { type?: string } | undefined;
  canGoBack?: () => boolean;
  dispatch: (action: { type: string }) => void;
};

function drawerAbove(start: Nav | undefined): Nav | undefined {
  for (let nav = start; nav; nav = nav.getParent?.()) if (nav.getState?.()?.type === 'drawer') return nav;
  return undefined;
}

/** A screen with nothing to go back to and a drawer above it gets the drawer button in the top left; a screen that can go back keeps its back arrow. */
export function useLeadingControl<P extends Pick<ScreenHeaderProps, 'onBack' | 'leading'>>(props: P): P {
  const navigation = useNavigation() as unknown as Nav;
  const drawer = props.onBack ? undefined : drawerAbove(navigation);
  const root = drawer !== undefined && navigation.canGoBack?.() !== true;
  const open = useCallback(() => drawer?.dispatch({ type: 'OPEN_DRAWER' }), [drawer]);
  return useMemo(() => (root ? { ...props, leading: 'drawer' as const, onBack: open } : props), [root, props, open]);
}
