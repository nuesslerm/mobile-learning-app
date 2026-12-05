import { Logger } from '@lib/logging';
import { backTo } from '@lib/navigation';
import {
  availableSkinsForBuild,
  defaultSkinForEnv,
  switchAppSkin,
  type SkinId,
} from '@lib/skin';
import { Stack } from '@lib/skin/layout';
import {
  AppearanceSettings,
  ScreenHeader,
  SegmentedControl,
  skinName,
  Text,
} from '@lib/skin/ui';

import { appearanceHintCopy, DESIGN_NAMES, skinChoicesFor } from '../domain/appearanceSkin';

export function AppearanceSettingsScreen() {
  const availableSkins = availableSkinsForBuild({
    dev: typeof __DEV__ !== 'undefined' && Boolean(__DEV__),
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
                void switchAppSkin(next as SkinId, skinName);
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
