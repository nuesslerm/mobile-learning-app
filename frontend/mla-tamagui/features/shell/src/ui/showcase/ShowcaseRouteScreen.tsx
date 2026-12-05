import {
  ActiveSkinThemeProvider,
  availableSkinsForBuild,
  defaultSkinForEnv,
  SHOWCASE_ITEMS,
  SkinProvider,
  SkinShowcase,
  SkinThemeBoundary,
  type SkinId,
} from '@lib/skin';
import { skinName as activeBuildSkin } from '@lib/skin/ui';
import { router, useLocalSearchParams, useNavigation } from 'expo-router';
import { useState, type ReactNode } from 'react';

import {
  renderExpoCounterpart,
  renderShowcaseApprovalSymbol,
  renderShowcaseExternalLink,
  wrapShowcasePickerGlass,
} from './expoCounterparts';

import { LAB_SKINS } from '../skin/labSkins';

const MULTI_SKIN_LAB =
  (typeof __DEV__ !== 'undefined' && __DEV__) || process.env.EXPO_PUBLIC_DEVICE_LAB === '1';

function ShowcaseSkin({ name, children }: { name: SkinId; children: ReactNode }) {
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
  const params = useLocalSearchParams<{ item?: string; skin?: string }>();
  const navigation = useNavigation();

  const buildSkin = defaultSkinForEnv(process.env.EXPO_PUBLIC_SKIN);
  const availableSkins = availableSkinsForBuild({
    dev: typeof __DEV__ !== 'undefined' && Boolean(__DEV__),
    deviceLab: process.env.EXPO_PUBLIC_DEVICE_LAB === '1',
    buildSkin,
  });

  const initialSkin: SkinId =
    availableSkins.includes('orca') && params.skin === 'orca'
      ? 'orca'
      : availableSkins.includes('tamagui') && params.skin === 'tamagui'
        ? 'tamagui'
        : activeBuildSkin;
  const [previewSkin, setPreviewSkin] = useState<SkinId>(initialSkin);

  const initialItemId = SHOWCASE_ITEMS.find((item) => item.id === params.item)?.id ?? SHOWCASE_ITEMS[0].id;
  const [selection, setSelection] = useState({ initialItemId, selectedId: initialItemId });
  if (selection.initialItemId !== initialItemId) {
    setSelection({ initialItemId, selectedId: initialItemId });
  }

  return (
    <ShowcaseSkin name={previewSkin}>
      <SkinShowcase
        selectedId={selection.selectedId}
        onSelect={(id) => setSelection({ initialItemId, selectedId: id })}
        skinName={previewSkin}
        availableSkins={availableSkins}
        onSelectSkin={setPreviewSkin}
        onBack={() => (router.canGoBack() ? router.back() : router.replace('/'))}
        onOpenDrawer={() => navigation.getParent()?.dispatch({ type: 'OPEN_DRAWER' })}
        renderNativeCounterpart={renderExpoCounterpart}
        renderApprovalSymbol={renderShowcaseApprovalSymbol}
        renderExternalLink={renderShowcaseExternalLink}
        wrapPickerButton={wrapShowcasePickerGlass}
      />
    </ShowcaseSkin>
  );
}
