import type { ScreenHeaderProps } from '@lib/skin';
import { useNavigation, usePathname } from 'expo-router';
import { useMemo } from 'react';

import { DESTINATIONS } from '../AppDrawerContent';

const TOP_LEVEL: ReadonlySet<string> = new Set(DESTINATIONS.map((d) => d.href));

type Nav = {
  getId?: () => string | undefined;
  getParent?: () => Nav | undefined;
  getState?: () => { type?: string } | undefined;
  dispatch: (action: { type: string }) => void;
};

function drawerAbove(start: Nav | undefined): Nav | undefined {
  for (let nav = start; nav; nav = nav.getParent?.()) {
    if (nav.getId?.() === '/(app)' || nav.getState?.()?.type === 'drawer') return nav;
  }
  return undefined;
}

export function useDrawerOpener(): (() => void) | undefined {
  const navigation = useNavigation() as unknown as Nav;
  const pathname = usePathname();
  const drawer = TOP_LEVEL.has(pathname) ? drawerAbove(navigation) : undefined;
  return useMemo(() => drawer ? () => drawer.dispatch({ type: 'OPEN_DRAWER' }) : undefined, [drawer]);
}

export function useLeadingControl<P extends Pick<ScreenHeaderProps, 'onBack' | 'leading'>>(props: P): P {
  const open = useDrawerOpener();
  return useMemo(() => open ? { ...props, leading: 'drawer' as const, onBack: open } : props, [props, open]);
}
