import { profiledRoute } from '@lib/app-platform';
import { ActiveSkinThemeProvider, AppearancePreferenceContextProvider, SkinGallery, SkinProvider, SkinThemeBoundary, type AppearancePreferenceValue } from '@lib/skin';
import { Stack, router, useLocalSearchParams } from 'expo-router';
import { useEffect, useMemo, useState, type ReactNode } from 'react';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

// A lab build (the export the browser tests run against) carries both skins for this one route, so one export proves both.
// The comparison is written out so the bundler drops the require, and with it the other skin, from every other build.
const LAB_SKINS =
  process.env.EXPO_PUBLIC_DEVICE_LAB === '1'
    ? (require('@feature/shell/labSkins') as typeof import('@feature/shell/labSkins')).LAB_SKINS
    : null;

/** The build's skin, or in a lab build the one `skin=tamagui|orca` names. */
function GallerySkin({ name, children }: { name?: string; children: ReactNode }) {
  const lab = LAB_SKINS && (name === 'tamagui' || name === 'orca') ? LAB_SKINS[name] : null;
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
 * Every entry of the skin contract: `/gallery` lists the sections, `/gallery?section=<name>` shows one.
 * `scheme=light|dark` pins the appearance, so one device can show both.
 */
function GalleryRoute() {
  const { section, scheme, skin } = useLocalSearchParams<{ section?: string; scheme?: string; skin?: string }>();
  const { top, bottom } = useSafeAreaInsets();
  // drawn on the client only: its sheets and viewers are portals, which a static render cannot draw
  const [mounted, setMounted] = useState(false);
  useEffect(() => setMounted(true), []);
  const appearance = useMemo<AppearancePreferenceValue>(
    () => ({ preference: scheme === 'light' || scheme === 'dark' ? scheme : 'system', select: () => undefined }),
    [scheme]
  );
  if (!mounted) return null;
  return (
    <GallerySkin name={skin}>
    <AppearancePreferenceContextProvider value={appearance}>
      <SkinThemeBoundary>
        <Stack.Screen options={{ headerShown: false, title: 'Skin gallery' }} />
        <SkinGallery section={section} topInset={top} bottomInset={bottom} onOpen={(next) => router.setParams({ section: next })} />
      </SkinThemeBoundary>
    </AppearancePreferenceContextProvider>
    </GallerySkin>
  );
}

export default profiledRoute('shell/gallery', GalleryRoute);
