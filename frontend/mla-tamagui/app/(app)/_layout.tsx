import { Stack } from '@lib/skin/layout';
import { useGlobalSearchParams, usePathname } from 'expo-router';
import { Drawer } from 'expo-router/drawer';
import type { ViewStyle } from 'react-native';
import { Platform, StyleSheet, View, useWindowDimensions } from 'react-native';

import { AppDrawerContent, useResolvedScheme } from '@feature/shell';

/**
 * The app's only navigation shell.
 *
 * Web gets a plain CSS string rather than a computed number, and that is not
 * stylistic: `react-native-drawer-layout`'s `getDrawerWidthWeb` passes a
 * string straight through as real CSS, while a `useWindowDimensions()` number
 * renders `width: 0px` on a static web export -- the pre-render has no real
 * window and the 0 is never recomputed after hydration. App #1 hit this and
 * documented it; the same navigator is in use here.
 */
// The drawer keeps an entry for each time it was opened, and one can outlive a trip to Settings; only route entries and the parents count as history.
function canGoBack(navigation: { getState: () => { history?: { type: string }[] }; getParent: () => { canGoBack: () => boolean } | undefined }) {
  const routes = navigation.getState().history?.filter((entry) => entry.type === 'route').length ?? 1;
  return routes > 1 || (navigation.getParent()?.canGoBack() ?? false);
}

export default function AppLayout() {
  const path = usePathname();
  const { workspace } = useGlobalSearchParams<{ workspace?: string }>();
  const workspaceTabsOpen = path === '/coding-agent' && workspace === '1';
  const { width } = useWindowDimensions();
  const scheme = useResolvedScheme();
  const drawerWidth: ViewStyle['width'] =
    Platform.OS === 'web'
      ? ('min(75%, 360px)' as ViewStyle['width'])
      : Math.min(width * 0.75, 360);

  // iOS in the dark shows a grey of its own behind the pushed-back screen; everywhere else the skin's page colour.
  const iosDark = Platform.OS === 'ios' && scheme === 'dark';
  const drawer = (
      <Drawer
        drawerContent={(props) => <AppDrawerContent {...props} />}
        screenOptions={({ navigation }) => ({
          headerShown: false,
          drawerType: 'back',
          drawerStyle: { width: drawerWidth },
          sceneStyle: { backgroundColor: 'transparent' },
          overlayColor: 'transparent',
          keyboardDismissMode: 'on-drag',
          // The sidebar opens by swipe only where the top left shows the drawer button; a back arrow gives that edge to back-swipe.
          swipeEnabled: !canGoBack(navigation) && !workspaceTabsOpen,
          swipeEdgeWidth: 40,
        })}
      >
        <Drawer.Screen name="(content)" />
      </Drawer>
  );
  // The page colour is a layer behind the navigator, not a box around it: a box of the skin's would remount the
  // navigator, and lose where the user is, each time the skin changes.
  return (
    <View style={[styles.shell, iosDark && styles.iosDark]}>
      {iosDark ? null : (
        <View pointerEvents="none" style={StyleSheet.absoluteFill}>
          <Stack fill surface="base" />
        </View>
      )}
      {drawer}
    </View>
  );
}

const styles = StyleSheet.create({
  shell: { flex: 1, zIndex: 0 },
  iosDark: { backgroundColor: '#121212' },
});
