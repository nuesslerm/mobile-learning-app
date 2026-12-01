import { Logger } from '@lib/logging';
import { type IconName } from '@lib/skin';
import { Row, Stack } from '@lib/skin/layout';
import { Icon, InsetGroup, ListItem, ScreenHeader, ScreenScroll, Text } from '@lib/skin/ui';
import * as React from 'react';
import { Linking } from 'react-native';

import { backTo } from '@lib/navigation';

const REPOSITORY_URL = 'https://github.com/nuesslerm/mobile-learning-app';
const LICENCES_URL = `${REPOSITORY_URL}/blob/main/LICENSE`;
const NOT_AVAILABLE = 'not available in this build';

type AppInfo = {
  version: string | null;
  channel: string | null;
};

async function loadAppInfo(): Promise<AppInfo> {
  try {
    const [constants, updates] = await Promise.all([
      import('expo-constants'),
      import('expo-updates'),
    ]);
    const config = constants.default.expoConfig ?? null;
    const info: AppInfo = {
      version: config?.version ?? null,
      channel: updates.channel ?? null,
    };
    Logger.withMetadata({
      version: info.version,
      channel: info.channel,
    }).info('settings.about.app_info_loaded');
    return info;
  } catch (err) {
    Logger.withError(err).warn('settings.about.app_info_load_failed');
    return { version: null, channel: null };
  }
}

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
        <Text testID={`${testID}Value`}>{value?.trim() ? value : NOT_AVAILABLE}</Text>
      </Stack>
    </Row>
  );
}

function openUrl(href: string, event: string): () => void {
  return () => {
    Logger.info(event, { href });
    void Linking.openURL(href);
  };
}

export function AboutSettingsScreen() {
  const [info, setInfo] = React.useState<AppInfo>({
    version: null,
    channel: null,
  });

  React.useEffect(() => {
    let alive = true;
    void loadAppInfo().then((next) => {
      if (alive) setInfo(next);
    });
    return () => {
      alive = false;
    };
  }, []);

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
          <AboutValueRow icon="info" label="App version" value={info.version} testID="AboutSettingsScreen-Version" />
          <AboutValueRow icon="zap" label="Update channel" value={info.channel} testID="AboutSettingsScreen-Channel" />
        </InsetGroup>
        <Text variant="muted" caps marginX="lg" testID="AboutSettingsScreen-GroupLabelLinks">
          Resources
        </Text>
        <InsetGroup testID="AboutSettingsScreen-GroupLinks">
          <ListItem variant="grouped" onPress={openUrl(REPOSITORY_URL, 'settings.about.open_repository')} testID="AboutSettingsScreen-Repository">
            <Row align="center" gap="md" testID="AboutSettingsScreen-RepositoryContent">
              <Icon name="code" size={18} tone="muted" testID="AboutSettingsScreen-RepositoryIcon" />
              <Text testID="AboutSettingsScreen-RepositoryLabel">Repository</Text>
            </Row>
          </ListItem>
          <ListItem variant="grouped" onPress={openUrl(LICENCES_URL, 'settings.about.open_licences')} testID="AboutSettingsScreen-Licences">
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
