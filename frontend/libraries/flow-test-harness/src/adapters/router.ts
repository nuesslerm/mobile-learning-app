// The expo-router stub records navigation in `flowRouterState`; this module is the typed handle a test uses to seed
// params and read what the screen navigated to.
import { flowRouterState as state, resetFlowRouterState, type NavigationThemeValue, type RouterCall } from './flowRouterState';

export type { NavigationThemeValue, RouterCall };

export interface RouterHarness {
  /** Seed what `useLocalSearchParams()` returns; a mounted screen re-renders with them, as when expo-router follows a link
   * to the same route with other params (the screen is updated, not remounted). Wrap the call in `act`. */
  setParams(params: Record<string, string | undefined>): void;
  setPathname(pathname: string): void;
  /** Every router call so far, oldest first. */
  calls(): RouterCall[];
  /** Hrefs passed to `router.push`, oldest first. */
  pushes(): string[];
  lastPush(): string | undefined;
  lastReplace(): string | undefined;
  reset(): void;
}

export function routerHarness(): RouterHarness {
  return {
    setParams: (params) => {
      state().params = params;
      state().listeners?.forEach((notify) => notify());
    },
    setPathname: (pathname) => {
      state().pathname = pathname;
    },
    calls: () => [...state().calls],
    pushes: () => state().calls.filter((c) => c[0] === 'push').map((c) => c[1] as string),
    lastPush: () => state().calls.filter((c) => c[0] === 'push').map((c) => c[1] as string).at(-1),
    lastReplace: () => state().calls.filter((c) => c[0] === 'replace').map((c) => c[1] as string).at(-1),
    reset: resetRouterHarness,
  };
}

/** Draws the `options.header` of a Stack.Screen (a screen's, or a layout's whose name ends the pathname); call it before the render. */
export function setStackHeadersRendered(rendered: boolean): void {
  state().stackHeadersRendered = rendered;
}

/** What the last mounted ThemeProvider received; undefined before one mounts. */
export function navigationTheme(): NavigationThemeValue | undefined {
  return state().theme;
}

export function resetRouterHarness(): void {
  resetFlowRouterState();
}
