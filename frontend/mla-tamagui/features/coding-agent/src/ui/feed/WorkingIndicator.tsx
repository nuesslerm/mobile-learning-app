import { useSkin } from '@lib/skin';

export function WorkingIndicator(): React.ReactElement {
  const { Spinner, Stack, Text } = useSkin();
  return (
    <Stack testID="WorkingIndicator" align="center" gap="xs" paddingY="xs">
      <Spinner />
      <Text variant="muted">Working…</Text>
    </Stack>
  );
}
