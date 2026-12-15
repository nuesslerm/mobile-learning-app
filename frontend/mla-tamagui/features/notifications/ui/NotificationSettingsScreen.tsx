import { Logger } from '@lib/logging';
import { backTo } from '@lib/navigation';
import { Row, Stack } from '@lib/skin/layout';
import { Icon, InsetGroup, ListItem, ScreenHeader, ScreenScroll, Text, ToggleGroup } from '@lib/skin/ui';
import * as React from 'react';

import {
  DEFAULT_NOTIFICATION_PREFS,
  NOTIFICATION_CATEGORIES,
  NOTIFICATION_CHOICES,
  type CategoryId,
} from '../domain/notificationCategories';

export function NotificationSettingsScreen() {
  const [prefs, setPrefs] = React.useState<Record<CategoryId, 'on' | 'off'>>(DEFAULT_NOTIFICATION_PREFS);

  return (
    <Stack fill surface="base" testID="NotificationSettingsScreen">
      <ScreenHeader
        glass
        testID="NotificationSettingsScreenHeader"
        title="Notifications"
        onBack={() => {
          Logger.info('settings.notifications.back', { to: '/settings' });
          backTo('/settings');
        }}
      />
      <ScreenScroll testID="NotificationSettingsScreen-ScrollView">
        <InsetGroup testID="NotificationSettingsScreen-Group">
          {NOTIFICATION_CATEGORIES.map((category) => (
            <ListItem key={category.id} variant="grouped" testID={`NotificationSettingsScreen-Row-${category.id}`}>
              <Row align="center" distribute="between" gap="md" fill testID={`NotificationSettingsScreen-RowContent-${category.id}`}>
                <Row align="center" gap="md" fill testID={`NotificationSettingsScreen-RowLeading-${category.id}`}>
                  <Icon name={category.icon} size={18} tone="muted" testID={`NotificationSettingsScreen-Icon-${category.id}`} />
                  <Text testID={`NotificationSettingsScreen-Label-${category.id}`}>{category.label}</Text>
                </Row>
                <ToggleGroup
                  size="sm"
                  options={NOTIFICATION_CHOICES}
                  value={prefs[category.id]}
                  onValueChange={(value) => {
                    Logger.info('settings.notifications.categoryChanged', { category: category.id, value });
                    setPrefs((prev) => ({ ...prev, [category.id]: value === 'on' ? 'on' : 'off' }));
                  }}
                  testID={`NotificationSettingsScreen-Toggle-${category.id}`}
                />
              </Row>
            </ListItem>
          ))}
        </InsetGroup>
        <Text variant="muted" marginX="lg" testID="NotificationSettingsScreen-Note">
          Local only — this screen is not connected to an account service.
        </Text>
      </ScreenScroll>
    </Stack>
  );
}
