import type { ReactElement, ReactNode } from 'react';
import {
  Children, Fragment, createElement, isValidElement, useCallback, useContext, useRef, useState, useSyncExternalStore,
} from 'react';

import { drawerNavigationContext, flowRouterState as state } from '../flowRouterState';
import { renderNativeHeader } from './nativeHeaderTwin';
import type { StubOf } from './types';

// Header options and navigation objects are react-navigation shapes that are not exported as one type.
type Options = any;
type Navigation = any;
type Route = { key: string; name: string; params: Record<string, string | undefined> };
type ScreenProps = { name?: string; options?: Options | ((p: { route: Route; navigation: Navigation }) => Options); children?: ReactNode };
const subscribe = (notify: () => void) => { const r = state(); r.listeners = r.listeners ?? new Set(); r.listeners.add(notify); return () => { r.listeners?.delete(notify); }; };
const pathname = () => state().pathname ?? '/';
const useFocusEffect = (callback: () => void | (() => void)) => {
  const subscribeFocus = useCallback((notify: () => void) => {
    const route = pathname();
    let focused = true;
    let cleanup: void | (() => void) = callback();
    const unsubscribe = subscribe(() => {
      const next = pathname() === route;
      if (next !== focused) {
        cleanup?.();
        cleanup = next ? callback() : undefined;
        focused = next;
      }
      notify();
    });
    return () => {
      unsubscribe();
      cleanup?.();
    };
  }, [callback]);
  useSyncExternalStore(subscribeFocus, pathname, pathname);
};
const navigationRef = { current: null as unknown, isReady: () => false, addListener: () => () => {} };
const useParams = () => useSyncExternalStore(subscribe, () => state().params, () => state().params);
const router = { prefetch: () => {}, push: (h: string) => { state().calls.push(['push', h]); }, replace: (h: string) => { state().calls.push(['replace', h]); }, back: () => { state().calls.push(['back']); }, navigate: (h: string) => { state().calls.push(['navigate', h]); }, canGoBack: () => true, setParams: () => {} };
// A layout's <Stack/>/<Slot/> mounts the current route screen when it has no
// children; renderRoute seeds g.__flowRouter.screen with the nested chain.
// A navigator keeps the screen it was given when it mounted: rendering the chain moves g.__flowRouter.screen on to the
// leaf, so a navigator that renders again by itself (a param change) would otherwise skip the layouts under it.
const useMountedScreen = () => useState(() => state().screen)[0];
const ScreenSlot = (p: { children?: ReactNode }) => {
  const screen = useMountedScreen();
  return p.children ?? (screen ? createElement(screen) : null);
};
// A screen inside the expo-router/drawer stub has the drawer as its navigation parent; drawer actions bubble up to it.
const useNavigation = (): Navigation => {
  const drawer = useContext(drawerNavigationContext);
  const outer = state().outerStackDepth;
  const parent = outer === undefined ? drawer : { getParent: () => drawer, getState: () => ({ type: 'stack', index: outer }), dispatch: (action: { type: string }) => drawer?.dispatch(action) };
  return { setOptions() {}, addListener: () => () => {}, getParent: () => parent, getState: () => ({ type: 'stack', index: state().stackDepth ?? 0 }), dispatch: (action: { type: string }) => drawer?.dispatch(action) };
};

// Opt-in (setStackHeadersRendered): the navigator's bar has no DOM, and turning it on for every test would move the editor-route goldens.
const headersRendered = () => state().stackHeadersRendered === true;
const resolveOptions = (options: ScreenProps['options'], props: { route: Route; navigation: Navigation }): Options => (typeof options === 'function' ? options(props) : options) ?? {};
const renderHeader = (options: Options, route: Route, navigation: Navigation, version?: number): ReactNode => {
  if (options.headerShown === false) return null;
  if (typeof options.header === 'function') return options.header({ navigation, route, options, back: undefined });
  return renderNativeHeader(options, version);
};
// How many times this screen's options object was replaced: a bar rebuilt from a new object is what recreates an open UIMenu on a phone.
const ScreenOptions = (props: ScreenProps) => {
  const navigation = useNavigation();
  const held = useRef<{ options: unknown; version: number }>({ options: undefined, version: 0 });
  if (!headersRendered()) return null;
  const route: Route = { key: props.name ?? 'screen', name: props.name ?? 'screen', params: state().params };
  const options = resolveOptions(props.options, { route, navigation });
  if (held.current.options !== options) held.current = { options, version: held.current.version + 1 };
  return renderHeader(options, route, navigation, held.current.version);
};
// A name matches the end of the pathname, a [param] segment any one segment; `index` never matches.
const nameMatches = (name: string, pathname: string | undefined) => {
  const want = name.split('/').filter(Boolean);
  const have = (pathname ?? '').split('?')[0]!.split('/').filter(Boolean);
  if (want.length === 0 || want.length > have.length) return false;
  return want.every((segment, i) => segment !== 'index' && (/^\[.+\]$/.test(segment) || segment === have[have.length - want.length + i]));
};
const declaredScreens = (children: ReactNode): ScreenProps[] => Children.toArray(children).flatMap((child) => {
  if (!isValidElement(child)) return [];
  const props = (child as ReactElement<ScreenProps>).props;
  if (child.type === Fragment) return declaredScreens(props.children);
  return child.type === ScreenOptions && typeof props.name === 'string' ? [props] : [];
});
// <Stack> children are route declarations, not content: a layout names every child screen and the slot must still mount
// the current route. With headers on, the declaration matching the pathname draws its header above it.
const StackNavigator = (props: { children?: ReactNode }) => {
  const navigation = useNavigation();
  const screen = useMountedScreen();
  const body = screen ? createElement(screen) : null;
  if (!headersRendered()) return body;
  const declared = declaredScreens(props.children).find((screen) => nameMatches(screen.name!, state().pathname));
  if (!declared) return body;
  const route: Route = { key: declared.name!, name: declared.name!, params: state().params };
  const header = renderHeader(resolveOptions(declared.options, { route, navigation }), route, navigation);
  return header ? createElement(Fragment, null, header, body) : body;
};

type NavigationTheme = { dark: boolean; colors: Record<string, string> };
// ThemeProvider records its value instead of wrapping: an element would move every golden that mounts the root.
const DefaultTheme = { dark: false, colors: { primary: 'rgb(0, 122, 255)', background: 'rgb(242, 242, 242)', card: 'rgb(255, 255, 255)', text: 'rgb(28, 28, 30)', border: 'rgb(216, 216, 216)', notification: 'rgb(255, 59, 48)' } };
const DarkTheme = { dark: true, colors: { primary: 'rgb(10, 132, 255)', background: 'rgb(1, 1, 1)', card: 'rgb(18, 18, 18)', text: 'rgb(229, 229, 231)', border: 'rgb(39, 39, 41)', notification: 'rgb(255, 69, 58)' } };
const ThemeProvider = (props: { value?: NavigationTheme; children?: ReactNode }) => { state().theme = props.value; return props.children ?? null; };

const useRouter = () => router;
const usePathname = () => state().pathname ?? '/';
const Link = (p: { href: unknown; testID?: string; children?: ReactNode }) => createElement('a', { href: String(p.href), 'data-testid': p.testID }, p.children);
const Stack = Object.assign(StackNavigator, { Screen: ScreenOptions });

const mod = {
  router, useRouter, useLocalSearchParams: useParams, useGlobalSearchParams: useParams, usePathname,
  useNavigationContainerRef: () => navigationRef, useRootNavigationState: () => ({ routes: [] }), useSegments: () => [],
  useIsFocused: () => true, useFocusEffect, useNavigation, Link, Stack, Slot: ScreenSlot, Redirect: () => null,
  ThemeProvider, DefaultTheme, DarkTheme,
} satisfies StubOf<typeof import('expo-router')>;

export default mod;
export const useLocalSearchParams = useParams;
export const useGlobalSearchParams = useParams;
export const Slot = ScreenSlot;
export const Redirect = () => null;
export const useNavigationContainerRef = mod.useNavigationContainerRef;
export const useRootNavigationState = mod.useRootNavigationState;
export const useSegments = mod.useSegments;
export const useIsFocused = mod.useIsFocused;
export { router, useRouter, usePathname, useFocusEffect, useNavigation, Link, Stack, ThemeProvider, DefaultTheme, DarkTheme };
