import { profiledRoute } from '@lib/app-platform';
import {
  ActiveSkinThemeProvider,
  ALL_SKINS,
  AppearancePreferenceContextProvider,
  useAppearancePreference,
  SkinGallery,
  SkinProvider,
  SkinThemeBoundary,
  switchAppSkin,
  useSkinSelection,
  type AppearancePreferenceValue,
} from '@lib/skin';
import { skinName } from '@lib/skin/ui';
import { Stack, router, useLocalSearchParams } from 'expo-router';
import { useMemo, useState, type ReactNode } from 'react';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

import { LAB_SKINS } from '@feature/shell/labSkins';
import { useDrawerOpener } from '@feature/shell';
import { useHydrated } from '@/lib/useHydrated';

// Multi-skin lab builds (dev or device-lab web/native exports) carry all four skins; production single-skin builds alias labSkins to null.
const MULTI_SKIN_LAB =
  (typeof __DEV__ !== 'undefined' && __DEV__) || process.env.EXPO_PUBLIC_DEVICE_LAB === '1';

/** The active skin, or in a dev/lab build the one `skin=tamagui|orca|rn|shadcn` names. */
function DsGoldenSkin({ name, children }: { name?: string; children: ReactNode }) {
  const lab = MULTI_SKIN_LAB && LAB_SKINS && ALL_SKINS.find((id) => id === name) ? LAB_SKINS[name as keyof typeof LAB_SKINS] : null;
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
  const openMenu = useDrawerOpener();
  const { top, bottom } = useSafeAreaInsets();
  // `?skin=` pins one skin for a golden capture; without it the selector drives the app-wide skin, so Buoy and this sheet agree and no screen remounts.
  const [pinnedSkin, setPinnedSkin] = useState<string | undefined>(skin);
  const selection = useSkinSelection();
  const activeSkin = pinnedSkin ? (ALL_SKINS.find((id) => id === pinnedSkin) ?? skinName) : selection;
  const selectSkin = (id: string) => (pinnedSkin ? setPinnedSkin(id) : void switchAppSkin(id as (typeof ALL_SKINS)[number]));
  // drawn on the client only: its sheets and viewers are portals, which a static render cannot draw
  const mounted = useHydrated();
  const app = useAppearancePreference();
  const appearance = useMemo<AppearancePreferenceValue>(
    () => ({ preference: scheme === 'light' || scheme === 'dark' ? scheme : app.preference, select: () => undefined }),
    [scheme, app.preference]
  );
  if (!mounted) return null;
  return (
    <DsGoldenSkin name={pinnedSkin}>
      <AppearancePreferenceContextProvider value={appearance}>
        <SkinThemeBoundary>
          <Stack.Screen options={{ headerShown: false, title: 'DS golden tests' }} />
          <SkinGallery
            section={section}
            topInset={top}
            bottomInset={bottom}
            skins={MULTI_SKIN_LAB && LAB_SKINS ? { available: ALL_SKINS, active: activeSkin, onSelect: selectSkin } : undefined}
            onOpen={(next) => router.setParams({ section: next })}
            onBack={() => (router.canGoBack() ? router.back() : router.replace('/'))}
            onMenu={openMenu}
          />
        </SkinThemeBoundary>
      </AppearancePreferenceContextProvider>
    </DsGoldenSkin>
  );
}

export default profiledRoute('shell/ds-golden-tests', DsGoldenTestsRoute);
