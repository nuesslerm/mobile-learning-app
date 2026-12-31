type DrawerNavigation = {
  getState: () => { history?: { type: string }[] };
  getParent: () => { canGoBack: () => boolean } | undefined;
};

/** The drawer logs an entry each time it opens, and one can outlive a trip to Settings; only route entries and the parents count as back history. */
export function drawerCanGoBack(navigation: DrawerNavigation): boolean {
  const routes = navigation.getState().history?.filter((entry) => entry.type === 'route').length ?? 1;
  return routes > 1 || (navigation.getParent()?.canGoBack() ?? false);
}

type RouteTree = { type?: string; key?: string; routes: readonly { state?: RouteTree }[] };

export function drawerKey(state: RouteTree | undefined): string | undefined {
  if (!state) return undefined;
  if (state.type === 'drawer') return state.key;
  for (const route of state.routes) {
    const key = drawerKey(route.state);
    if (key) return key;
  }
  return undefined;
}
