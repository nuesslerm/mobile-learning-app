// expo-router/drawer's navigator is expo-router's runtime and its vendored react-navigation ships Flow syntax jsdom
// cannot parse. The drawer itself is real: react-native-drawer-layout, the view expo-router's DrawerView renders,
// resolved from the package's own expo-router (flowTestConfig) and closed until a screen or the content opens it.
import type { ComponentType, ReactNode } from 'react';
import { createContext, createElement, useContext, useMemo, useState } from 'react';
import type { StyleProp, ViewStyle } from 'react-native';
import { ScrollView, StyleSheet } from 'react-native';
import { Drawer as DrawerLayout } from 'react-native-drawer-layout';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

import { drawerNavigationContext, flowRouterState } from '../flowRouterState';

export { useDrawerProgress } from 'react-native-drawer-layout';

const DrawerStatusContext = createContext<'open' | 'closed'>('closed');

export function useDrawerStatus() {
  return useContext(DrawerStatusContext);
}

const DRAWER_ACTIONS: Record<string, (open: boolean) => boolean> = {
  OPEN_DRAWER: () => true,
  CLOSE_DRAWER: () => false,
  TOGGLE_DRAWER: (open) => !open,
};

const noop = () => undefined;

type Navigation = { dispatch(action: { type: string }): void; openDrawer(): void; closeDrawer(): void; canGoBack?: () => boolean };
type DrawerOptions = { drawerType?: string; drawerPosition?: string; drawerStyle?: unknown; overlayColor?: string; overlayAccessibilityLabel?: string };
type DrawerProps = {
  drawerContent?: (props: { state: unknown; navigation: Navigation; descriptors: object }) => ReactNode;
  screenOptions?: DrawerOptions | ((props: { navigation: Navigation }) => DrawerOptions);
};

export function Drawer({ drawerContent, screenOptions }: DrawerProps) {
  const [open, setOpen] = useState(false);
  const navigation = useMemo(() => {
    const dispatch = (action: { type: string }) => {
      const next = DRAWER_ACTIONS[action?.type];
      if (next) setOpen(next);
    };
    return {
      dispatch,
      openDrawer: () => dispatch({ type: 'OPEN_DRAWER' }),
      closeDrawer: () => dispatch({ type: 'CLOSE_DRAWER' }),
      toggleDrawer: () => dispatch({ type: 'TOGGLE_DRAWER' }),
      getParent: () => undefined,
      getState: () => ({ type: 'drawer' }),
      setOptions: noop,
      addListener: () => noop,
      isFocused: () => true,
    };
  }, []);
  const options: DrawerOptions = (typeof screenOptions === 'function' ? screenOptions({ navigation: { ...navigation, canGoBack: () => false } }) : screenOptions) ?? {};
  const state = { key: 'drawer', index: 0, routes: [{ key: '(content)', name: '(content)' }], history: [] };
  // the screen it mounted with: see useMountedScreen in the expo-router stub
  const mounted: ComponentType | undefined = useState(() => flowRouterState().screen)[0];
  const screen = mounted ? createElement(mounted) : null;

  return createElement(
    drawerNavigationContext.Provider,
    { value: navigation },
    createElement(
      DrawerLayout,
      {
        open,
        onOpen: navigation.openDrawer,
        onClose: navigation.closeDrawer,
        drawerType: options.drawerType ?? 'front',
        drawerPosition: options.drawerPosition ?? 'left',
        drawerStyle: options.drawerStyle,
        overlayStyle: { backgroundColor: options.overlayColor ?? 'rgba(0, 0, 0, 0.5)' },
        overlayAccessibilityLabel: options.overlayAccessibilityLabel,
        // The export's `body { overflow: hidden }` is the phone's screen edge: the content slid aside goes off it.
        style: styles.screenEdge,
        renderDrawerContent: () =>
          createElement(
            DrawerStatusContext.Provider,
            { value: open ? 'open' : 'closed' },
            drawerContent ? drawerContent({ state, navigation, descriptors: {} }) : null
          ),
      },
      screen
    )
  );
}
Drawer.Screen = function DrawerScreen(): null {
  return null;
};

const SPACING = 12;

// The vendored DrawerContentScrollView needs a NavigationContainer for its text direction; this is its body for ltr.
export function DrawerContentScrollView({ contentContainerStyle, style, children, ...rest }: { contentContainerStyle?: StyleProp<ViewStyle>; style?: StyleProp<ViewStyle>; children?: ReactNode; [name: string]: unknown }) {
  const insets = useSafeAreaInsets();
  return createElement(
    ScrollView,
    {
      ...rest,
      contentContainerStyle: [
        {
          paddingTop: SPACING + insets.top,
          paddingBottom: SPACING + insets.bottom,
          paddingStart: SPACING + insets.left,
          paddingEnd: SPACING,
        },
        contentContainerStyle,
      ],
      style: [styles.container, style],
    },
    children
  );
}

const styles = StyleSheet.create({ container: { flex: 1 }, screenEdge: { overflow: 'hidden' } });

export default { Drawer, DrawerContentScrollView };
