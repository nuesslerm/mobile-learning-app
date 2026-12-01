import { Logger } from '@lib/logging';
import { backTo } from '@lib/navigation';
import { Stack } from '@lib/skin/layout';
import { AppearanceSettings, ScreenHeader, Text, skinName } from '@lib/skin/ui';

const DESIGN_NAMES = { tamagui: 'App', orca: 'Orca' };

export function AppearanceSettingsScreen() {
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
          <Text variant="muted" testID="AppearanceSettingsScreen-DesignHint">
            The design is part of the build: App is this app's own look, Orca mirrors the Orca app. Another design is another build of the app.
          </Text>
        </Stack>
      </AppearanceSettings>
    </Stack>
  );
}
