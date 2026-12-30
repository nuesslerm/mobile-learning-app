import {
  ActiveSkinThemeProvider,
  ALL_SKINS,
  AppearancePreferenceContextProvider,
  availableSkinsForBuild,
  defaultSkinForEnv,
  IsolatedShowcaseState,
  SHOWCASE_ITEMS,
  SkinProvider,
  SkinShowcase,
  SkinThemeBoundary,
  useSkinSelection,
  type SkinId,
} from '@lib/skin';
import { skinName as activeBuildSkin } from '@lib/skin/ui';
import { router, useLocalSearchParams } from 'expo-router';
import { useState, type ReactNode } from 'react';

import { useDrawerOpener } from '../skin/useLeadingControl';

import {
  renderShowcaseApprovalSymbol,
  renderShowcaseExternalLink,
} from './showcaseNative';

import { LAB_SKINS } from '../skin/labSkins';

const MULTI_SKIN_LAB =
  (typeof __DEV__ !== 'undefined' && __DEV__) || process.env.EXPO_PUBLIC_DEVICE_LAB === '1';

export function ShowcaseSkin({ name, children }: { name: SkinId; children: ReactNode }) {
  const lab = MULTI_SKIN_LAB && LAB_SKINS ? LAB_SKINS[name] : null;
  if (!lab) return children;
  return (
    <lab.Root>
      <ActiveSkinThemeProvider value={lab.Theme}>
        <SkinProvider value={lab.skin}>
          <SkinThemeBoundary>{children}</SkinThemeBoundary>
        </SkinProvider>
      </ActiveSkinThemeProvider>
    </lab.Root>
  );
}

export function ShowcaseRouteScreen() {
  const params = useLocalSearchParams<{ item?: string; scheme?: string; skin?: string; state?: string }>();
  const openMenu = useDrawerOpener();

  const buildSkin = defaultSkinForEnv(process.env.EXPO_PUBLIC_SKIN);
  const availableSkins = availableSkinsForBuild({
    dev: typeof __DEV__ !== 'undefined' && Boolean(__DEV__),
    deviceLab: process.env.EXPO_PUBLIC_DEVICE_LAB === '1',
    buildSkin,
  });

  const appSkin = useSkinSelection();
  const initialSkin: SkinId = ALL_SKINS.find((id) => id === params.skin && availableSkins.includes(id)) ?? (availableSkins.includes(appSkin) ? appSkin : activeBuildSkin);
  const [previewSkin, setPreviewSkin] = useState<SkinId>(initialSkin);
  const [seenAppSkin, setSeenAppSkin] = useState(appSkin);
  if (seenAppSkin !== appSkin) {
    setSeenAppSkin(appSkin);
    if (availableSkins.includes(appSkin)) setPreviewSkin(appSkin);
  }

  if (params.state !== undefined) {
    const isolated = <IsolatedShowcaseState itemId={params.item} stateId={params.state} skinName={previewSkin} SkinWrap={ShowcaseSkin} />;
    // `scheme=light|dark` pins the appearance of the one state, as on /ds-golden-tests, so a capture can take both.
    if (params.scheme !== 'light' && params.scheme !== 'dark') return isolated;
    return (
      <AppearancePreferenceContextProvider value={{ preference: params.scheme, select: () => undefined }}>
        <SkinThemeBoundary>{isolated}</SkinThemeBoundary>
      </AppearancePreferenceContextProvider>
    );
  }

  const initialItemId = SHOWCASE_ITEMS.find((item) => item.id === params.item)?.id ?? SHOWCASE_ITEMS[0].id;

  return (
      <SkinShowcase
        key={initialItemId}
        initialItemId={initialItemId}
        skinName={previewSkin}
        SkinWrap={ShowcaseSkin}
        availableSkins={availableSkins}
        onSelectSkin={setPreviewSkin}
        onBack={() => (router.canGoBack() ? router.back() : router.replace('/'))}
        onOpenDrawer={openMenu}
        renderApprovalSymbol={renderShowcaseApprovalSymbol}
        renderExternalLink={renderShowcaseExternalLink}
      />
  );
}
