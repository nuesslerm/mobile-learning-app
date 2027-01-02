// MUST be first, and must be a side-effect import. Nothing else imports the
// logger, so if this moves below something that logs during module init, every
// Logger.* call silently no-ops -- and that absence looks exactly like the app
// simply being quiet. App #1 carries the same comment for the same reason.
import '../lib/logger';
import '../lib/tracing';
import { onSpanEnd } from '../lib/tracing';
// Second, so a throw while the imports below evaluate is still logged as app.crash.
import '@lib/app-platform/crashHandlerBoot';

import { useLifetime } from '@lib/effects';
import { appConfig } from '@lib/app-config';
import { useHeaderHeightStore } from '@lib/navigation';
import { getBootSkin, subscribeSkinSelection } from '@lib/skin';
import { RootProvider } from '@lib/skin/ui';
import { configureMascotStorage } from '@lib/skin/mascot';
import AsyncStorage from '@react-native-async-storage/async-storage';
import { getLinkingURL } from 'expo-linking';
import { Stack, ThemeProvider, router, usePathname, useGlobalSearchParams, useNavigationContainerRef, type ErrorBoundaryProps, type Href } from 'expo-router';
import { getRouteInfoFromState } from 'expo-router/build/global-state/getRouteInfoFromState';
import { Fragment, type ReactNode } from 'react';
import { Linking, Platform, StyleSheet } from 'react-native';
import { GestureHandlerRootView } from 'react-native-gesture-handler';
import { FadeIn, FadeOut } from 'react-native-reanimated';
import { SafeAreaProvider } from 'react-native-safe-area-context';
import { Toaster } from 'sonner-native';
import { FullWindowOverlay } from 'react-native-screens';
import { Logger } from '@lib/logging';
import { buoyEnabled, ContextBoundary, FailureNotice, ReportingBoundary, reportRenderCrash } from '@lib/app-platform';
import { AgentDock } from '@feature/coding-agent/AgentDock';
import { CodingAgentContainer } from '@feature/coding-agent/CodingAgentContainer';
import { registerBuoyRouteTree, useBuoyRouteTree } from '@lib/app-platform/buoyRouterStore';

import { isBareLaunch, launchDestination } from '../lib/launch';
import { DeviceRunnerRoot, editorPageSource, PreparedEditorPages } from '@/features/leetcode';
import { recordRoute, startPerfRecorder } from '@/features/perf-recorder';

import {
  NavigationTouchBoundary,
  observeNativeChrome,
  observeRouteChanges,
  SkinRoot,
  useNavigationTheme,
} from '@feature/shell';

// Expo Go can normalize a bare update URL to an empty string, skipping +native-intent.
// Seed the landscape screen before the portrait drawer mounts, only for a bare reader preview.
export const unstable_settings =
  Platform.OS === 'ios' && appConfig.initialRoute === '/reader' && isBareLaunch(getLinkingURL() ?? '')
    ? { anchor: 'reader' }
    : {};

// A require, not an import: production inlines the flag and Platform.OS, so a flagless or native build (the CI's EAS
// Update bakes the flag in for its seed) folds this branch away and the lab's web-only Alert never reaches the bundle.
if (process.env.EXPO_PUBLIC_DEVICE_LAB === '1' && Platform.OS === 'web') {
  // eslint-disable-next-line @typescript-eslint/no-require-imports -- see above
  require('@/lib/device-lab').installDeviceLab();
}

const InputSession =
  process.env.EXPO_PUBLIC_DEVICE_LAB === '1' &&
  process.env.EXPO_PUBLIC_DEVICE_INPUTS === '1' &&
  (Platform.OS === 'ios' || Platform.OS === 'web')
    ? require('@/lib/device-lab/InputSession').InputSession
    : Fragment;

const FixtureLaunch =
  process.env.EXPO_PUBLIC_SCENARIOS === '1'
    ? (require('../lib/fixture-build/FixtureLaunch') as typeof import('../lib/fixture-build/FixtureLaunch')).FixtureLaunch
    : Fragment;

/**
 * The toast host, pushed clear of the screen header.
 *
 * sonner-native defaults to `offset: 0` (src/constants.ts), and its host mounts
 * above every screen -- so a toast landed ON the header. Measured: toast at
 * y16-90 over a header occupying y0-71, covering the problem title outright at
 * exactly the moment the toast is telling you what just happened to it.
 *
 * Computing the offset from the header's padding constants was tried first and
 * was wrong by 12px -- 59 against a real 71 -- because the header's content row
 * is whatever its title and subtitle need. So the header reports its measured
 * height and this reads it; nothing predicts anything.
 *
 * Falls back to a bare top inset while no header has laid out yet (a screen
 * with no ScreenHeader at all), which is the right answer there anyway.
 */
// Reanimated on web only runs predefined entering/exiting animations; sonner's custom worklets log a warning.
function observeAppChrome(tamagui: boolean) {
  if (Platform.OS !== 'ios') return;
  // Under every other skin the skin's own OrcaNativeAppearance owns the native scheme; a second writer would fight it.
  if (!tamagui) return;

  const { usePresetThemeStore } = require('@lib/tamagui-design-system/theme') as typeof import('@lib/tamagui-design-system/theme');
  return observeNativeChrome({
    getSnapshot: () => usePresetThemeStore.getState().themeMode,
    subscribe: usePresetThemeStore.subscribe,
  });
}

void configureMascotStorage(AsyncStorage);
startPerfRecorder(onSpanEnd);

const WEB_TOAST_ANIMATION = { enter: FadeIn.duration(200), exit: FadeOut.duration(200) };
const PreviewTools = buoyEnabled
  ? (require('@feature/shell/BuoyPreviewTools') as typeof import('@feature/shell/BuoyPreviewTools')).BuoyPreviewTools
  : null;

function BuoyDevTools() {
  const { visualCapture } = useGlobalSearchParams<{ visualCapture?: string }>();
  const path = usePathname();
  if (!PreviewTools || path === '/reader' || visualCapture === '1') return null;
  const tools = <PreviewTools />;
  return Platform.OS === 'ios' ? <FullWindowOverlay>{tools}</FullWindowOverlay> : tools;
}

/** The mascot rides above every screen, native modals included: on iOS those live in a window of their own. */
function MascotOverlay({ children }: { children: ReactNode }) {
  const { item, state } = useGlobalSearchParams<{ item?: string; state?: string }>();
  const path = usePathname();
  // An isolated showcase state stands alone: what captures or crawls it must not meet the mascot.
  if (appConfig.initialRoute === '/reader' || path === '/reader' || (path === '/showcase' && item && state)) return null;
  if (Platform.OS !== 'ios') return children;
  return (
    <FullWindowOverlay>
      <GestureHandlerRootView style={StyleSheet.absoluteFill} pointerEvents="box-none">
        {children}
      </GestureHandlerRootView>
    </FullWindowOverlay>
  );
}

function HeaderClearToaster() {
  const headerHeight = useHeaderHeightStore((state) => state.height);
  return (
    <Toaster
      enableStacking
      offset={headerHeight + 8}
      animation={Platform.OS === 'web' ? WEB_TOAST_ANIMATION : undefined}
    />
  );
}

/** Expo Router renders this in place of a route that threw; it is reported there and the route can be retried. */
export function ErrorBoundary({ error, retry }: ErrorBoundaryProps) {
  useLifetime(() => reportRenderCrash('route', error));
  return <FailureNotice onRetry={() => void retry()} />;
}

export default function RootLayout() {
  const navigationTheme = useNavigationTheme();

  const navigation = useNavigationContainerRef();
  const routeTree = useBuoyRouteTree();
  const buoyRouteTree = PreviewTools ? routeTree : null;
  // The route tree is the build's own and the navigation ref never changes: both are read once, as the root appears.
  useLifetime(() => {
    let tamagui = getBootSkin() === 'tamagui';
    let stopChrome = observeAppChrome(tamagui);
    const stopSkin = subscribeSkinSelection(() => {
      const next = getBootSkin() === 'tamagui';
      if (next === tamagui) return;
      tamagui = next;
      stopChrome?.();
      stopChrome = observeAppChrome(tamagui);
    });
    const stopBuoy = PreviewTools ? registerBuoyRouteTree(buoyRouteTree) : undefined;
    let active = true;
    const stopLogging = observeRouteChanges(
      () => {
        const state = navigation.isReady() ? navigation.getRootState() : undefined;
        const current = state?.routes[state.index];
        if (!current || (current.name === '__root' && !current.state)) return undefined;
        const { pathname, segments } = getRouteInfoFromState(state);
        return { pathname, unmatched: segments.includes('+not-found') };
      },
      (listener) => {
        const stopState = navigation.addListener('state', listener);
        return () => {
          stopState();
          navigation.current?.removeListener('state', listener);
        };
      },
      (pathname) => {
        if (Platform.OS === 'web') return;
        const open = (url: string | null = null) => {
          const target = launchDestination(pathname, appConfig.initialRoute, url);
          if (!active || !target || !navigation.isReady()) return;
          if (getRouteInfoFromState(navigation.getRootState()).pathname === pathname) {
            router.replace(target as Href);
          }
        };
        // On cold iOS Expo Go launches the Expo URL can be empty while React Native retains the intent.
        if (Platform.OS === 'ios' && !getLinkingURL()) {
          void Linking.getInitialURL().then(open, () => {
            Logger.warn('navigation.initial_url_unavailable');
            open(null);
          });
        } else open(null);
      },
      recordRoute,
    );
    return () => {
      active = false;
      stopLogging();
      stopBuoy?.();
      stopSkin();
      stopChrome?.();
    };
  });

  return (
    <ReportingBoundary name="root" fallback={(recover) => <FailureNotice onRetry={recover} />}>
    <SafeAreaProvider>
      <FixtureLaunch>
      <NavigationTouchBoundary>
        <ContextBoundary name="root-provider"><RootProvider><InputSession>
            {/* Headers are ON here. The leetcode routes set their own titles
                and header buttons via Stack.Screen -- the editor's Info button
                is the only way into the problem description. Only the drawer
                group hides its header, because its screens carry their own. */}
            <ContextBoundary name="skin-root"><SkinRoot>
            <DeviceRunnerRoot>
            <ContextBoundary name="editor-pages"><PreparedEditorPages getSource={editorPageSource}>
            <ThemeProvider value={navigationTheme}>
            <ContextBoundary name="agent-dock"><AgentDock Container={CodingAgentContainer} Overlay={MascotOverlay}>
            <Stack screenOptions={{ orientation: 'portrait' }}>
              {/* `title` even though the header is hidden: a child route's
                  back button labels itself from its PARENT's title, so without
                  it the button reads "(app)" -- the route-group directory name
                  leaking into the UI. */}
              <Stack.Screen
                name="(app)"
                options={{ headerShown: false, title: 'Library' }}
              />
              <Stack.Screen
                name="settings"
                options={{ headerShown: false, presentation: 'modal' }}
              />
              {/* The leetcode group is a Stack of its own and its screens draw their
                  headers there; left on, this Stack paints a second bar captioned
                  with the group's name above them. */}
              <Stack.Screen name="reader" options={{ headerShown: false, orientation: 'landscape' }} />
              <Stack.Screen name="leetcode" options={{ headerShown: false }} />
              {/* Full screens, so they keep a header -- but it has to be the
                  app's own, or the title falls back to the route pattern. */}
              <Stack.Screen
                name="coding-agent"
                options={{
                  presentation: 'transparentModal',
                  headerShown: false,
                  animation: 'none',
                }}
              />
            </Stack>
            </AgentDock></ContextBoundary>
            </ThemeProvider>
            </PreparedEditorPages></ContextBoundary>
            </DeviceRunnerRoot>
            </SkinRoot></ContextBoundary>
            {/* Defaults, deliberately -- including `fullWindowOverlay`, which
                sonner sets true and which renders the toasts into a separate
                iOS UIWindow above every presented view controller. That is the
                same escape hatch the overlay routes need, already correct out
                of the box, so a toast fired from inside a transparentModal
                route lands above it rather than underneath. */}
            {/* sonner-native ships `enableStacking: false`
                  (src/constants.ts), so its own default is a plain vertical
                  list -- not the stacked pile sonner is known for. Opt in. */}
            <ContextBoundary name="toaster" optional>
              <HeaderClearToaster />
            </ContextBoundary>
            {PreviewTools && (
              <ContextBoundary name="buoy" optional>
                <BuoyDevTools />
              </ContextBoundary>
            )}
        </InputSession></RootProvider></ContextBoundary>
      </NavigationTouchBoundary>
      </FixtureLaunch>
    </SafeAreaProvider>
    </ReportingBoundary>
  );
}
