import { Logger } from '@lib/logging';
import { backTo } from '@lib/navigation';
import { useSkin, useSkinTheme } from '@lib/skin';
import { router } from 'expo-router';

import { SettingsRow } from './SettingsRow';

export function SettingsIndexScreen() {
  const skin = useSkin();
  const { appearanceName } = useSkinTheme();

  return (
    <skin.Stack grow surface="base" testID="SettingsIndexScreen">
      <skin.ScreenHeader
        glass
        overContent
        testID="SettingsIndexScreenHeader"
        title="Settings"
        onBack={() => {
          Logger.info('settings.index.back', { to: '/' });
          if (router.canGoBack()) router.back();
          else backTo('/');
        }}
      />
      <skin.ScreenScroll underHeader testID="SettingsIndexScreen-ScrollView">
        <skin.InsetGroup testID="SettingsIndexScreen-GroupProfile">
          <SettingsRow
            icon="user"
            label="Profile"
            value="Ada Lovelace"
            href="/settings/profile"
            testID="SettingsRow-Profile"
          />
        </skin.InsetGroup>
        <skin.Text variant="muted" caps marginX="lg"
          testID="SettingsIndexScreen-GroupLabelPreferences"
        >
          Preferences
        </skin.Text>
        <skin.InsetGroup testID="SettingsIndexScreen-GroupPreferences">
          <SettingsRow
            icon="palette"
            label="Appearance"
            value={appearanceName}
            href="/settings/appearance"
            testID="SettingsRow-Appearance"
          />
          <SettingsRow
            icon="bell"
            label="Notifications"
            href="/settings/notifications"
            testID="SettingsRow-Notifications"
          />
        </skin.InsetGroup>
        <skin.Text variant="muted" caps marginX="lg"
          testID="SettingsIndexScreen-GroupLabelSystem"
        >
          System
        </skin.Text>
        <skin.InsetGroup testID="SettingsIndexScreen-GroupSystem">
          <SettingsRow
            icon="hard-drive"
            label="Storage"
            href="/settings/storage"
            testID="SettingsRow-Storage"
          />
          <SettingsRow
            icon="info"
            label="About"
            value="1.0.0"
            href="/settings/about"
            testID="SettingsRow-About"
          />
        </skin.InsetGroup>
      </skin.ScreenScroll>
    </skin.Stack>
  );
}
