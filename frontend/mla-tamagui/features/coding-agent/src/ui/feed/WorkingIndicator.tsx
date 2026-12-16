import { Stack, Text } from '@lib/skin/layout';
import { Spinner } from '@lib/skin/ui';

export function WorkingIndicator(): React.ReactElement {
  return (
    <Stack testID="WorkingIndicator" align="center" gap="xs" paddingY="xs">
      <Spinner />
      <Text variant="muted">Working…</Text>
    </Stack>
  );
}
