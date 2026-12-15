import { Logger } from '@lib/logging';
import { backTo } from '@lib/navigation';
import { type IconName } from '@lib/skin';
import { Row, Stack, Text } from '@lib/skin/layout';
import { Icon, InsetGroup, ListItem, ScreenHeader, ScreenScroll } from '@lib/skin/ui';
import Constants from 'expo-constants';
import * as Updates from 'expo-updates';
import { Linking } from 'react-native';

import {
  formatAppInfoValue,
  LICENCES_URL,
  REPOSITORY_URL,
  type AppInfo,
} from '../domain/appInfo';

// Both are constants of the installed build, known before the first render.
const APP_INFO: AppInfo = {
  version: Constants.expoConfig?.version ?? null,
  channel: Updates.channel ?? null,
};

type AboutValueRowProps = {
  icon: IconName;
  label: string;
  value: string | null | undefined;
  testID: string;
};

function AboutValueRow({ icon, label, value, testID }: AboutValueRowProps) {
  return (
    <Row align="center" distribute="between" gap="md" paddingX="lg" paddingY="md" testID={testID}>
      <Row align="center" gap="md" fill testID={`${testID}Leading`}>
        <Icon name={icon} size={18} tone="muted" testID={`${testID}Icon`} />
        <Text tone="muted" testID={`${testID}Label`}>
          {label}
        </Text>
      </Row>
      <Stack fill testID={`${testID}ValueWrap`}>
        <Text testID={`${testID}Value`}>{formatAppInfoValue(value)}</Text>
      </Stack>
    </Row>
  );
}

export function AboutSettingsScreen() {
  return (
    <Stack fill surface="base" testID="AboutSettingsScreen">
      <ScreenHeader
        glass
        testID="AboutSettingsScreenHeader"
        title="About"
        onBack={() => {
          Logger.info('settings.about.back', { to: '/settings' });
          backTo('/settings');
        }}
      />
      <ScreenScroll testID="AboutSettingsScreen-ScrollView">
        <InsetGroup testID="AboutSettingsScreen-GroupApp">
          <AboutValueRow icon="info" label="App version" value={APP_INFO.version} testID="AboutSettingsScreen-Version" />
          <AboutValueRow icon="zap" label="Update channel" value={APP_INFO.channel} testID="AboutSettingsScreen-Channel" />
        </InsetGroup>
        <Text variant="muted" caps marginX="lg" testID="AboutSettingsScreen-GroupLabelLinks">
          Resources
        </Text>
        <InsetGroup testID="AboutSettingsScreen-GroupLinks">
          <ListItem
            variant="grouped"
            onPress={() => {
              Logger.info('settings.about.open_repository', { href: REPOSITORY_URL });
              void Linking.openURL(REPOSITORY_URL);
            }}
            testID="AboutSettingsScreen-Repository"
          >
            <Row align="center" gap="md" testID="AboutSettingsScreen-RepositoryContent">
              <Icon name="code" size={18} tone="muted" testID="AboutSettingsScreen-RepositoryIcon" />
              <Text testID="AboutSettingsScreen-RepositoryLabel">Repository</Text>
            </Row>
          </ListItem>
          <ListItem
            variant="grouped"
            onPress={() => {
              Logger.info('settings.about.open_licences', { href: LICENCES_URL });
              void Linking.openURL(LICENCES_URL);
            }}
            testID="AboutSettingsScreen-Licences"
          >
            <Row align="center" gap="md" testID="AboutSettingsScreen-LicencesContent">
              <Icon name="globe" size={18} tone="muted" testID="AboutSettingsScreen-LicencesIcon" />
              <Text testID="AboutSettingsScreen-LicencesLabel">Open-source licences</Text>
            </Row>
          </ListItem>
        </InsetGroup>
      </ScreenScroll>
    </Stack>
  );
}
