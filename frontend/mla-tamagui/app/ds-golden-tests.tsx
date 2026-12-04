import { profiledRoute } from '@lib/app-platform';
import {
  ActiveSkinThemeProvider,
  AppearancePreferenceContextProvider,
  SkinGallery,
  SkinProvider,
  SkinThemeBoundary,
  type AppearancePreferenceValue,
} from '@lib/skin';
import { Stack, router, useLocalSearchParams } from 'expo-router';
import { useMemo, type ReactNode } from 'react';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

import { LAB_SKINS } from '@feature/shell/labSkins';
import { useHydrated } from '@/lib/useHydrated';

// Multi-skin lab builds (dev or device-lab web/native exports) carry both skins; production single-skin builds alias labSkins to null.
const MULTI_SKIN_LAB =
  (typeof __DEV__ !== 'undefined' && __DEV__) || process.env.EXPO_PUBLIC_DEVICE_LAB === '1';

/** The active skin, or in a dev/lab build the one `skin=tamagui|orca` names. */
function DsGoldenSkin({ name, children }: { name?: string; children: ReactNode }) {
  const lab = MULTI_SKIN_LAB && LAB_SKINS && (name === 'tamagui' || name === 'orca') ? LAB_SKINS[name] : null;
  if (!lab) return children;
  return (
    <lab.Root>
      <ActiveSkinThemeProvider value={lab.Theme}>
        <SkinProvider value={lab.skin}>{children}</SkinProvider>
      </ActiveSkinThemeProvider>
    </lab.Root>
  );
}

/**
 * Every entry of the skin contract: `/ds-golden-tests` lists the sections, `/ds-golden-tests?section=<name>` shows one.
 * `scheme=light|dark` pins the appearance, so one device can show both.
 */
function DsGoldenTestsRoute() {
  const { section, scheme, skin } = useLocalSearchParams<{ section?: string; scheme?: string; skin?: string }>();
  const { top, bottom } = useSafeAreaInsets();
  // drawn on the client only: its sheets and viewers are portals, which a static render cannot draw
  const mounted = useHydrated();
  const appearance = useMemo<AppearancePreferenceValue>(
    () => ({ preference: scheme === 'light' || scheme === 'dark' ? scheme : 'system', select: () => undefined }),
    [scheme]
  );
  if (!mounted) return null;
  return (
    <DsGoldenSkin name={skin}>
      <AppearancePreferenceContextProvider value={appearance}>
        <SkinThemeBoundary>
          <Stack.Screen options={{ headerShown: false, title: 'DS golden tests' }} />
          <SkinGallery
            section={section}
            topInset={top}
            bottomInset={bottom}
            onOpen={(next) => router.setParams({ section: next })}
            onBack={() => (router.canGoBack() ? router.back() : router.replace('/'))}
          />
        </SkinThemeBoundary>
      </AppearancePreferenceContextProvider>
    </DsGoldenSkin>
  );
}

export default profiledRoute('shell/ds-golden-tests', DsGoldenTestsRoute);
