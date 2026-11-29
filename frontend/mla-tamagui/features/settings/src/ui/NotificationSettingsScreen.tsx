import { Logger } from '@lib/logging';
import { backTo } from '@lib/navigation';
import { useSkin, type IconName } from '@lib/skin';
import * as React from 'react';

type CategoryId = 'push' | 'digest' | 'updates';

const CATEGORIES: { id: CategoryId; label: string; icon: IconName }[] = [
  { id: 'push', label: 'Push notifications', icon: 'zap' },
  { id: 'digest', label: 'Digest email', icon: 'message-square' },
  { id: 'updates', label: 'Product updates', icon: 'sparkles' },
];
const CHOICES = [
  { value: 'off', label: 'Off' },
  { value: 'on', label: 'On' },
];

export function NotificationSettingsScreen() {
  const skin = useSkin();
  const [prefs, setPrefs] = React.useState<Record<CategoryId, 'on' | 'off'>>({
    push: 'on',
    digest: 'off',
    updates: 'on',
  });

  return (
    <skin.Stack grow surface="base" testID="NotificationSettingsScreen">
      <skin.ScreenHeader
        glass
        testID="NotificationSettingsScreenHeader"
        title="Notifications"
        onBack={() => {
          Logger.info('settings.notifications.back', { to: '/settings' });
          backTo('/settings');
        }}
      />
      <skin.ScreenScroll testID="NotificationSettingsScreen-ScrollView">
        <skin.InsetGroup testID="NotificationSettingsScreen-Group">
          {CATEGORIES.map((category) => (
            <skin.ListItem key={category.id} variant="grouped" testID={`NotificationSettingsScreen-Row-${category.id}`}>
              <skin.Row align="center" justify="between" gap="md" grow testID={`NotificationSettingsScreen-RowContent-${category.id}`}>
                <skin.Row align="center" gap="md" grow testID={`NotificationSettingsScreen-RowLeading-${category.id}`}>
                  <skin.Icon name={category.icon} size={18} tone="muted" testID={`NotificationSettingsScreen-Icon-${category.id}`} />
                  <skin.Text testID={`NotificationSettingsScreen-Label-${category.id}`}>{category.label}</skin.Text>
                </skin.Row>
                <skin.ToggleGroup
                  size="sm"
                  options={CHOICES}
                  value={prefs[category.id]}
                  onValueChange={(value) => {
                    Logger.info('settings.notifications.categoryChanged', { category: category.id, value });
                    setPrefs((prev) => ({ ...prev, [category.id]: value === 'on' ? 'on' : 'off' }));
                  }}
                  testID={`NotificationSettingsScreen-Toggle-${category.id}`}
                />
              </skin.Row>
            </skin.ListItem>
          ))}
        </skin.InsetGroup>
        <skin.Text variant="muted" marginX="lg" testID="NotificationSettingsScreen-Note">
          Local only — this screen is not connected to an account service.
        </skin.Text>
      </skin.ScreenScroll>
    </skin.Stack>
  );
}
