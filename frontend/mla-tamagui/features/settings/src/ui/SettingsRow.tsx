import { Logger } from '@lib/logging';
import { useSkin, type IconName } from '@lib/skin';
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
  const skin = useSkin();
  return (
    <skin.ListItem
      variant="grouped"
      showChevron
      onPress={() => {
        Logger.info('settings.row.pressed', { href, label });
        router.push(href);
      }}
      testID={testID}
    >
      <skin.Row align="center" gap="md" grow testID={`${testID}Content`}>
        <skin.Icon name={icon} size={18} tone="muted" testID={`${testID}Icon`} />
        <skin.Text grow testID={`${testID}Label`}>
          {label}
        </skin.Text>
        {value ? (
          <skin.Text tone="muted" testID={`${testID}Value`}>
            {value}
          </skin.Text>
        ) : null}
      </skin.Row>
    </skin.ListItem>
  );
}
