type DrawerNavigation = {
  getState: () => { history?: { type: string }[] };
  getParent: () => { canGoBack: () => boolean } | undefined;
};

/** The drawer logs an entry each time it opens, and one can outlive a trip to Settings; only route entries and the parents count as back history. */
export function drawerCanGoBack(navigation: DrawerNavigation): boolean {
  const routes = navigation.getState().history?.filter((entry) => entry.type === 'route').length ?? 1;
  return routes > 1 || (navigation.getParent()?.canGoBack() ?? false);
}
