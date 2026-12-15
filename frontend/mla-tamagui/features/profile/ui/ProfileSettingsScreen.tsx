import { Logger } from '@lib/logging';
import { backTo } from '@lib/navigation';
import { Row, Stack } from '@lib/skin/layout';
import { Button, Icon, InsetGroup, ScreenHeader, ScreenScroll, Text } from '@lib/skin/ui';
import * as React from 'react';

import { DEFAULT_PROFILE, formatProfileField } from '../domain/profileDefaults';

export function ProfileSettingsScreen() {
  const [displayName, setDisplayName] = React.useState<string>(DEFAULT_PROFILE.displayName);
  const [account, setAccount] = React.useState<string>(DEFAULT_PROFILE.account);

  const handleSignOut = () => {
    setDisplayName('');
    setAccount('');
  };

  return (
    <Stack fill surface="base" testID="ProfileSettingsScreen">
      <ScreenHeader
        glass
        testID="ProfileSettingsScreenHeader"
        title="Profile"
        onBack={() => {
          Logger.info('settings.profile.back', { to: '/settings' });
          backTo('/settings');
        }}
      />
      <ScreenScroll testID="ProfileSettingsScreen-ScrollView">
        <InsetGroup testID="ProfileSettingsScreen-Group">
          <Row align="center" distribute="between" gap="md" paddingX="lg" paddingY="md" testID="ProfileSettingsScreen-DisplayNameRow">
            <Row align="center" gap="md" fill testID="ProfileSettingsScreen-DisplayNameLeading">
              <Icon name="pencil" size={18} tone="muted" testID="ProfileSettingsScreen-DisplayNameIcon" />
              <Text tone="muted" testID="ProfileSettingsScreen-DisplayNameLabel">
                Display name
              </Text>
            </Row>
            <Text testID="ProfileSettingsScreen-DisplayNameValue">{formatProfileField(displayName, 'Not set')}</Text>
          </Row>
          <Row align="center" distribute="between" gap="md" paddingX="lg" paddingY="md" testID="ProfileSettingsScreen-AccountRow">
            <Row align="center" gap="md" fill testID="ProfileSettingsScreen-AccountLeading">
              <Text tone="muted" testID="ProfileSettingsScreen-AccountLabel">
                Account
              </Text>
            </Row>
            <Text testID="ProfileSettingsScreen-AccountValue">{formatProfileField(account, 'Not signed in')}</Text>
          </Row>
          <Stack padding="md" testID="ProfileSettingsScreen-SignOutRow">
            <Button tone="danger" size="regular" icon="log-out" label="Sign out" onPress={handleSignOut} testID="ProfileSettingsScreen-SignOutButton" />
          </Stack>
        </InsetGroup>
        <Text variant="muted" marginX="lg" testID="ProfileSettingsScreen-Note">
          Local only — this screen is not connected to an account service.
        </Text>
      </ScreenScroll>
    </Stack>
  );
}
