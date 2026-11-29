import { Logger } from '@lib/logging';
import { useSkin, type IconName } from '@lib/skin';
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
  const skin = useSkin();
  return (
    <skin.Row align="center" justify="between" gap="md" paddingX="lg" paddingY="md" testID={testID}>
      <skin.Row align="center" gap="md" grow testID={`${testID}Leading`}>
        <skin.Icon name={icon} size={18} tone="muted" testID={`${testID}Icon`} />
        <skin.Text tone="muted" testID={`${testID}Label`}>
          {label}
        </skin.Text>
      </skin.Row>
      <skin.Stack grow testID={`${testID}ValueWrap`}>
        <skin.Text testID={`${testID}Value`}>{value?.trim() ? value : NOT_AVAILABLE}</skin.Text>
      </skin.Stack>
    </skin.Row>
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

  const skin = useSkin();
  return (
    <skin.Stack grow surface="base" testID="AboutSettingsScreen">
      <skin.ScreenHeader
        glass
        testID="AboutSettingsScreenHeader"
        title="About"
        onBack={() => {
          Logger.info('settings.about.back', { to: '/settings' });
          backTo('/settings');
        }}
      />
      <skin.ScreenScroll testID="AboutSettingsScreen-ScrollView">
        <skin.InsetGroup testID="AboutSettingsScreen-GroupApp">
          <AboutValueRow icon="info" label="App version" value={info.version} testID="AboutSettingsScreen-Version" />
          <AboutValueRow icon="zap" label="Update channel" value={info.channel} testID="AboutSettingsScreen-Channel" />
        </skin.InsetGroup>
        <skin.Text variant="muted" caps marginX="lg" testID="AboutSettingsScreen-GroupLabelLinks">
          Resources
        </skin.Text>
        <skin.InsetGroup testID="AboutSettingsScreen-GroupLinks">
          <skin.ListItem variant="grouped" onPress={openUrl(REPOSITORY_URL, 'settings.about.open_repository')} testID="AboutSettingsScreen-Repository">
            <skin.Row align="center" gap="md" testID="AboutSettingsScreen-RepositoryContent">
              <skin.Icon name="code" size={18} tone="muted" testID="AboutSettingsScreen-RepositoryIcon" />
              <skin.Text testID="AboutSettingsScreen-RepositoryLabel">Repository</skin.Text>
            </skin.Row>
          </skin.ListItem>
          <skin.ListItem variant="grouped" onPress={openUrl(LICENCES_URL, 'settings.about.open_licences')} testID="AboutSettingsScreen-Licences">
            <skin.Row align="center" gap="md" testID="AboutSettingsScreen-LicencesContent">
              <skin.Icon name="globe" size={18} tone="muted" testID="AboutSettingsScreen-LicencesIcon" />
              <skin.Text testID="AboutSettingsScreen-LicencesLabel">Open-source licences</skin.Text>
            </skin.Row>
          </skin.ListItem>
        </skin.InsetGroup>
      </skin.ScreenScroll>
    </skin.Stack>
  );
}
