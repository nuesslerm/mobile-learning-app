import { Logger } from '@lib/logging';
import { backTo } from '@lib/navigation';
import { useSkinTheme } from '@lib/skin';
import { availableMascotStyles, mascotRig, useMascotChoice } from '@lib/skin/mascot';
import { Stack, Text } from '@lib/skin/layout';
import { InsetGroup, ScreenHeader, ScreenScroll } from '@lib/skin/ui';
import { router, useLocalSearchParams, useNavigationContainerRef } from 'expo-router';

import { drawerKey } from '../../domain/drawerHistory';
import { SettingsRow } from './SettingsRow';

export function SettingsIndexScreen() {
  const { appearanceName } = useSkinTheme();
  const choice = useMascotChoice();
  const { entry } = useLocalSearchParams<{ entry?: string }>();
  const navigation = useNavigationContainerRef();
  const mascotName = `${mascotRig(choice.id).name}${availableMascotStyles().length > 1 ? ` · ${choice.style === 'rendered' ? 'Rendered' : 'Vector'}` : ''}`;

  return (
    <Stack fill surface="base" testID="SettingsIndexScreen">
      <ScreenHeader
        glass
        overContent
        testID="SettingsIndexScreenHeader"
        title="Settings"
        leading={entry === 'sidebar' ? 'drawer' : undefined}
        onBack={() => {
          Logger.info('settings.index.back', { to: '/' });
          if (entry === 'sidebar') {
            const target = drawerKey(navigation.getRootState());
            if (target) navigation.dispatch({ type: 'OPEN_DRAWER', target });
          }
          if (router.canGoBack()) router.back();
          else backTo('/');
        }}
      />
      <ScreenScroll underHeader testID="SettingsIndexScreen-ScrollView">
        <InsetGroup testID="SettingsIndexScreen-GroupProfile">
          <SettingsRow
            icon="user"
            label="Profile"
            value="Ada Lovelace"
            href="/settings/profile"
            testID="SettingsRow-Profile"
          />
        </InsetGroup>
        <Text
          variant="muted"
          caps
          marginX="lg"
          testID="SettingsIndexScreen-GroupLabelPreferences"
        >
          Preferences
        </Text>
        <InsetGroup testID="SettingsIndexScreen-GroupPreferences">
          <SettingsRow
            icon="palette"
            label="Appearance"
            value={appearanceName}
            href="/settings/appearance"
            testID="SettingsRow-Appearance"
          />
          <SettingsRow
            icon="bot"
            label="Mascot"
            value={mascotName}
            href="/settings/mascot"
            testID="SettingsRow-Mascot"
          />
          <SettingsRow
            icon="bell"
            label="Notifications"
            href="/settings/notifications"
            testID="SettingsRow-Notifications"
          />
        </InsetGroup>
        <Text
          variant="muted"
          caps
          marginX="lg"
          testID="SettingsIndexScreen-GroupLabelSystem"
        >
          System
        </Text>
        <InsetGroup testID="SettingsIndexScreen-GroupSystem">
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
        </InsetGroup>
      </ScreenScroll>
    </Stack>
  );
}
