import { usePathname, useRootNavigationState } from 'expo-router';

type NavState = { type?: string; history?: { type: string }[]; routes?: { state?: NavState }[]; index?: number } | undefined;

function drawerOpen(state: NavState): boolean {
  if (!state) return false;
  if (state.type === 'drawer') return state.history?.[state.history.length - 1]?.type === 'drawer';
  const route = state.routes?.[state.index ?? 0];
  return drawerOpen(route?.state);
}

/** The pill belongs to the main screen: it hides while the sidebar is open and over the Settings modal. */
export function usePillVisible(): boolean {
  const pathname = usePathname();
  const root = useRootNavigationState() as NavState;
  return !drawerOpen(root) && !pathname.startsWith('/settings');
}
