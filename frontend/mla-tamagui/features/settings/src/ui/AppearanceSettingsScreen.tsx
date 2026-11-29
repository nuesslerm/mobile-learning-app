import { Logger } from '@lib/logging';
import { backTo } from '@lib/navigation';
import { useSkinPreference } from '@lib/skin';
import { Stack } from '@lib/skin/layout';
import { AppearanceSettings, ScreenHeader, SegmentedControl, Text } from '@lib/skin/ui';

const DESIGNS = [
  { value: 'tamagui', label: 'App' },
  { value: 'orca', label: 'Orca' },
];

export function AppearanceSettingsScreen() {
  const design = useSkinPreference();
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
          <Text variant="muted" testID="AppearanceSettingsScreen-DesignHint">
            App is this app's own look. Orca mirrors the Orca app where a screen has an Orca version.
          </Text>
          <SegmentedControl
            testID="AppearanceSettingsScreen-DesignControl"
            options={DESIGNS}
            value={design.preference}
            onChange={(value) => design.select(value === 'orca' ? 'orca' : 'tamagui')}
          />
        </Stack>
      </AppearanceSettings>
    </Stack>
  );
}
