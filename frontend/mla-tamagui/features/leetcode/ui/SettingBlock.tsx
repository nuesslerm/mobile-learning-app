import { Row, Stack, Text } from '@lib/skin/layout';
import type { ReactNode } from 'react';

/** One setting of the editor group: its title and what it does, with a switch beside them or a control under them. */
export function SettingBlock({ id, title, hint, trailing, children }: {
  /** The prefix of the block's testIDs. */
  id: string;
  title: string;
  hint: string;
  trailing?: ReactNode;
  children?: ReactNode;
}) {
  const hintText = <Text variant="muted" testID={`${id}Hint`}>{hint}</Text>;
  return (
    <Stack gap="sm" paddingX="md" paddingY="md" testID={`${id}Row`}>
      <Row align="center" distribute="between" gap="md">
        <Stack fill>
          <Text variant="strong" testID={`${id}Label`}>{title}</Text>
          {children ? null : hintText}
        </Stack>
        {trailing}
      </Row>
      {children}
      {children ? hintText : null}
    </Stack>
  );
}
