import { Logger } from '@lib/logging';
import { type IconName } from '@lib/skin';
import { Row } from '@lib/skin/layout';
import { Icon, ListItem, Text } from '@lib/skin/ui';
import { router, type Href } from 'expo-router';

export type SettingsRowProps = {
  icon: IconName;
  label: string;
  /** The current value, in grey on the right. */
  value?: string;
  href: Href;
  testID: string;
};

export function SettingsRow({ icon, label, value, href, testID }: SettingsRowProps) {
  return (
    <ListItem
      variant="grouped"
      showChevron
      onPress={() => {
        Logger.info('settings.row.pressed', { href, label });
        router.push(href);
      }}
      testID={testID}
    >
      <Row align="center" gap="md" fill testID={`${testID}Content`}>
        <Icon name={icon} size={18} tone="muted" testID={`${testID}Icon`} />
        <Text grow testID={`${testID}Label`}>
          {label}
        </Text>
        {value ? (
          <Text tone="muted" testID={`${testID}Value`}>
            {value}
          </Text>
        ) : null}
      </Row>
    </ListItem>
  );
}
