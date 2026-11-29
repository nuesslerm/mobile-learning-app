import { Logger } from '@lib/logging';
import { backTo } from '@lib/navigation';
import { useSkin } from '@lib/skin';
import * as React from 'react';

export function ProfileSettingsScreen() {
  const [displayName, setDisplayName] = React.useState('Ada Lovelace');
  const [account, setAccount] = React.useState('ada@example.com');

  const handleSignOut = () => {
    setDisplayName('');
    setAccount('');
  };

  const skin = useSkin();
  return (
    <skin.Stack grow surface="base" testID="ProfileSettingsScreen">
      <skin.ScreenHeader
        glass
        testID="ProfileSettingsScreenHeader"
        title="Profile"
        onBack={() => {
          Logger.info('settings.profile.back', { to: '/settings' });
          backTo('/settings');
        }}
      />
      <skin.ScreenScroll testID="ProfileSettingsScreen-ScrollView">
        <skin.InsetGroup testID="ProfileSettingsScreen-Group">
          <skin.Row align="center" justify="between" gap="md" paddingX="lg" paddingY="md" testID="ProfileSettingsScreen-DisplayNameRow">
            <skin.Row align="center" gap="md" grow testID="ProfileSettingsScreen-DisplayNameLeading">
              <skin.Icon name="pencil" size={18} tone="muted" testID="ProfileSettingsScreen-DisplayNameIcon" />
              <skin.Text tone="muted" testID="ProfileSettingsScreen-DisplayNameLabel">
                Display name
              </skin.Text>
            </skin.Row>
            <skin.Text testID="ProfileSettingsScreen-DisplayNameValue">{displayName || 'Not set'}</skin.Text>
          </skin.Row>
          <skin.Row align="center" justify="between" gap="md" paddingX="lg" paddingY="md" testID="ProfileSettingsScreen-AccountRow">
            <skin.Row align="center" gap="md" grow testID="ProfileSettingsScreen-AccountLeading">
              <skin.Text tone="muted" testID="ProfileSettingsScreen-AccountLabel">
                Account
              </skin.Text>
            </skin.Row>
            <skin.Text testID="ProfileSettingsScreen-AccountValue">{account || 'Not signed in'}</skin.Text>
          </skin.Row>
          <skin.Stack padding="md" testID="ProfileSettingsScreen-SignOutRow">
            <skin.Button tone="danger" size="regular" icon="log-out" label="Sign out" onPress={handleSignOut} testID="ProfileSettingsScreen-SignOutButton" />
          </skin.Stack>
        </skin.InsetGroup>
        <skin.Text variant="muted" marginX="lg" testID="ProfileSettingsScreen-Note">
          Local only — this screen is not connected to an account service.
        </skin.Text>
      </skin.ScreenScroll>
    </skin.Stack>
  );
}
