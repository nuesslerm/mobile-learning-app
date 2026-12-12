// The one handle the expo-router stub and the harness share: the stub records navigation here, the harness seeds
// params and reads the calls. A module, not a `globalThis` slot, so both sides are typed against the same shape.
import type { ComponentType } from 'react';
import { createContext } from 'react';

export type RouterCall = ['push' | 'replace' | 'navigate', string] | ['back'];

/** A react-navigation theme as the root's ThemeProvider receives it. */
export interface NavigationThemeValue {
  dark: boolean;
  colors: Record<string, string>;
}

export interface FlowRouterState {
  calls: RouterCall[];
  params: Record<string, string | undefined>;
  pathname?: string;
  listeners?: Set<() => void>;
  stackHeadersRendered?: boolean;
  theme?: NavigationThemeValue;
  screen?: ComponentType;
  stackDepth?: number;
  /** The index of a stack between the screen's own stack and the drawer, as when a push opened a fresh nested navigator. */
  outerStackDepth?: number;
}

/** What a screen inside the drawer stub sees as its navigation parent: drawer actions bubble up to it. */
export interface DrawerNavigation {
  dispatch(action: { type: string }): void;
}

let current: FlowRouterState = { calls: [], params: {} };

export const flowRouterState = (): FlowRouterState => current;
export const resetFlowRouterState = (): void => {
  current = { calls: [], params: {} };
};

export const drawerNavigationContext = createContext<DrawerNavigation | undefined>(undefined);
