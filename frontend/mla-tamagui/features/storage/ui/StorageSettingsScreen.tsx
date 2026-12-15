import { Logger } from '@lib/logging';
import { backTo } from '@lib/navigation';
import { Row, Stack } from '@lib/skin/layout';
import { Button, InsetGroup, ScreenHeader, ScreenScroll, StatTile, Text } from '@lib/skin/ui';
import * as React from 'react';

import { formatBytes, INITIAL_BUNDLE_BYTES, INITIAL_IMAGE_BYTES } from '../domain/formatBytes';

export function StorageSettingsScreen() {
  const [bundleBytes, setBundleBytes] = React.useState(INITIAL_BUNDLE_BYTES);
  const [imageBytes, setImageBytes] = React.useState(INITIAL_IMAGE_BYTES);

  const handleClearCache = () => {
    setBundleBytes(0);
    setImageBytes(0);
  };

  return (
    <Stack fill surface="base" testID="StorageSettingsScreen">
      <ScreenHeader
        glass
        testID="StorageSettingsScreenHeader"
        title="Storage"
        onBack={() => {
          Logger.info('settings.storage.back', { to: '/settings' });
          backTo('/settings');
        }}
      />
      <ScreenScroll testID="StorageSettingsScreen-ScrollView">
        <InsetGroup testID="StorageSettingsScreen-Group">
          <Row gap="sm" padding="md" testID="StorageSettingsScreen-Tiles">
            <StatTile icon="cpu" value={formatBytes(bundleBytes)} label="Bundle cache" />
            <StatTile icon="square" value={formatBytes(imageBytes)} label="Image cache" />
          </Row>
          <Stack padding="md" testID="StorageSettingsScreen-ClearRow">
            <Button tone="danger" size="regular" icon="trash-2" label="Clear cache" onPress={handleClearCache} testID="StorageSettingsScreen-ClearCacheButton" />
          </Stack>
        </InsetGroup>
        <Text variant="muted" marginX="lg" testID="StorageSettingsScreen-Note">
          Local only — this screen is not connected to an account service.
        </Text>
      </ScreenScroll>
    </Stack>
  );
}
