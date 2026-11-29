import { Stack } from '@lib/skin/layout';
import { Spinner, Text } from '@lib/skin/ui';

export function WorkingIndicator(): React.ReactElement {
  return (
    <Stack testID="WorkingIndicator" align="center" gap="xs" paddingY="xs">
      <Spinner />
      <Text variant="muted">Working…</Text>
    </Stack>
  );
}
