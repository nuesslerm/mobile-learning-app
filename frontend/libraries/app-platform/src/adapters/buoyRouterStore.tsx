import { RouterConfigContext } from 'expo-router/build/global-state/routerConfigContext';
import { useContext, type ContextType } from 'react';

type RouteNode = NonNullable<ContextType<typeof RouterConfigContext>>['routeNode'];

export const store: { routeNode: RouteNode } = { routeNode: null };
let owner: symbol | undefined;

export function useBuoyRouteTree(): RouteNode {
  return useContext(RouterConfigContext)?.routeNode ?? null;
}

export function registerBuoyRouteTree(routeNode: RouteNode) {
  const registration = Symbol();
  owner = registration;
  store.routeNode = routeNode;

  return () => {
    if (owner !== registration) return;
    owner = undefined;
    store.routeNode = null;
  };
}
