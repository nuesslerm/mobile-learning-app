import { Logger } from '@lib/logging';
import { backTo } from '@lib/navigation';
import { useSkin, useSkinPreference } from '@lib/skin';

const DESIGNS = [
  { value: 'tamagui', label: 'App' },
  { value: 'orca', label: 'Orca' },
];

export function AppearanceSettingsScreen() {
  const skin = useSkin();
  const design = useSkinPreference();
  return (
    <skin.Stack grow surface="base" testID="AppearanceSettingsScreen">
      <skin.ScreenHeader
        glass
        overContent
        testID="AppearanceSettingsScreenHeader"
        title="Appearance"
        onBack={() => {
          Logger.info('settings.appearance.back', { to: '/settings' });
          backTo('/settings');
        }}
      />
      <skin.AppearanceSettings testID="AppearanceSettingsScreen-ScrollView">
        <skin.Stack gap="sm" testID="AppearanceSettingsScreen-Design">
          <skin.Text variant="strong" testID="AppearanceSettingsScreen-DesignLabel">
            Design
          </skin.Text>
          <skin.Text variant="muted" testID="AppearanceSettingsScreen-DesignHint">
            App is this app's own look. Orca mirrors the Orca app where a screen has an Orca version.
          </skin.Text>
          <skin.SegmentedControl
            testID="AppearanceSettingsScreen-DesignControl"
            options={DESIGNS}
            value={design.preference}
            onChange={(value) => design.select(value === 'orca' ? 'orca' : 'tamagui')}
          />
        </skin.Stack>
      </skin.AppearanceSettings>
    </skin.Stack>
  );
}
