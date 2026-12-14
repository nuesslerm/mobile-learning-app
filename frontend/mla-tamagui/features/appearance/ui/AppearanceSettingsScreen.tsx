import { Logger } from '@lib/logging';
import { backTo } from '@lib/navigation';
import {
  availableSkinsForBuild,
  defaultSkinForEnv,
  switchAppSkin,
  useSkinSelection,
  type SkinId,
} from '@lib/skin';
import { Stack } from '@lib/skin/layout';
import {
  AppearanceSettings,
  ScreenHeader,
  SegmentedControl,
  Text,
} from '@lib/skin/ui';
import { Platform } from 'react-native';

import { appearanceHintCopy, DESIGN_NAMES, skinChoicesFor } from '../domain/appearanceSkin';

export function AppearanceSettingsScreen() {
  const skinName = useSkinSelection();
  const stagingPreview = (Platform.OS === 'ios' || Platform.OS === 'android') && process.env.EXPO_PUBLIC_APP_ENV === 'staging';
  const availableSkins = availableSkinsForBuild({
    dev: (typeof __DEV__ !== 'undefined' && __DEV__) || stagingPreview,
    deviceLab: process.env.EXPO_PUBLIC_DEVICE_LAB === '1',
    buildSkin: defaultSkinForEnv(process.env.EXPO_PUBLIC_SKIN),
  });
  const canSwitchSkin = availableSkins.length > 1;

  return (
    <Stack fill surface="base" testID="AppearanceSettingsScreen">
      <ScreenHeader
        glass
        overContent
        testID="AppearanceSettingsScreenHeader"
        title="Appearance"
        onBack={() => {
          Logger.info('settings.appearance.back', { to: '/settings' });
          backTo('/settings');
        }}
      />
      <AppearanceSettings testID="AppearanceSettingsScreen-ScrollView">
        <Stack gap="sm" testID="AppearanceSettingsScreen-Design">
          <Text variant="strong" testID="AppearanceSettingsScreen-DesignLabel">
            Design
          </Text>
          <Text testID="AppearanceSettingsScreen-DesignName">{DESIGN_NAMES[skinName]}</Text>
          {canSwitchSkin ? (
            <SegmentedControl
              options={skinChoicesFor(availableSkins)}
              value={skinName}
              onChange={(next) => {
                Logger.info('settings.appearance.skinChanged', { from: skinName, to: next });
                void switchAppSkin(next as SkinId).catch((error) => {
                  Logger.withError(error).warn('settings.appearance.skinSwitchFailed', { from: skinName, to: next });
                });
              }}
              testID="AppearanceSettingsScreen-SkinControl"
            />
          ) : null}
          <Text variant="muted" testID="AppearanceSettingsScreen-DesignHint">
            {appearanceHintCopy(canSwitchSkin)}
          </Text>
        </Stack>
      </AppearanceSettings>
    </Stack>
  );
}
