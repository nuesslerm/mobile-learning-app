import { Logger } from '@lib/logging';
import { backTo } from '@lib/navigation';
import { useSkin } from '@lib/skin';
import * as React from 'react';

function formatBytes(bytes: number): string {
  if (bytes === 0) return '0 B';
  const units = ['B', 'KB', 'MB', 'GB'];
  const i = Math.min(
    Math.floor(Math.log(bytes) / Math.log(1024)),
    units.length - 1
  );
  const value = bytes / 1024 ** i;
  return `${value.toFixed(value >= 10 ? 1 : 2)} ${units[i]}`;
}

const INITIAL_BUNDLE_BYTES = 50_510_000;
const INITIAL_IMAGE_BYTES = 134_900_000;

export function StorageSettingsScreen() {
  const [bundleBytes, setBundleBytes] = React.useState(INITIAL_BUNDLE_BYTES);
  const [imageBytes, setImageBytes] = React.useState(INITIAL_IMAGE_BYTES);

  const handleClearCache = () => {
    setBundleBytes(0);
    setImageBytes(0);
  };

  const skin = useSkin();
  return (
    <skin.Stack grow surface="base" testID="StorageSettingsScreen">
      <skin.ScreenHeader
        glass
        testID="StorageSettingsScreenHeader"
        title="Storage"
        onBack={() => {
          Logger.info('settings.storage.back', { to: '/settings' });
          backTo('/settings');
        }}
      />
      <skin.ScreenScroll testID="StorageSettingsScreen-ScrollView">
        <skin.InsetGroup testID="StorageSettingsScreen-Group">
          <skin.Row gap="sm" padding="md" testID="StorageSettingsScreen-Tiles">
            <skin.StatTile icon="cpu" value={formatBytes(bundleBytes)} label="Bundle cache" />
            <skin.StatTile icon="square" value={formatBytes(imageBytes)} label="Image cache" />
          </skin.Row>
          <skin.Stack padding="md" testID="StorageSettingsScreen-ClearRow">
            <skin.Button tone="danger" size="regular" icon="trash-2" label="Clear cache" onPress={handleClearCache} testID="StorageSettingsScreen-ClearCacheButton" />
          </skin.Stack>
        </skin.InsetGroup>
        <skin.Text variant="muted" marginX="lg" testID="StorageSettingsScreen-Note">
          Local only — this screen is not connected to an account service.
        </skin.Text>
      </skin.ScreenScroll>
    </skin.Stack>
  );
}
