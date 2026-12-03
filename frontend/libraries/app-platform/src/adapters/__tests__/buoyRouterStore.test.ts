import { expect, it } from 'vitest';

import { registerBuoyRouteTree, store } from '../buoyRouterStore';

it('Given two preview roots sharing an Expo route tree, when the older root detaches, then Buoy reads the tree until the active root detaches', () => {
  const tree = {
    type: 'layout' as const,
    route: '',
    contextKey: './_layout.tsx',
    children: [],
    dynamic: null,
    loadRoute: () => ({}),
  };
  const detachOlderRoot = registerBuoyRouteTree(tree);
  const detachActiveRoot = registerBuoyRouteTree(tree);

  detachOlderRoot();
  expect(store.routeNode).toBe(tree);

  detachActiveRoot();
  expect(store.routeNode).toBeNull();
});
