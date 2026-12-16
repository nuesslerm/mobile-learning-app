import { useSkinTheme } from '@lib/skin';
import { Row, Stack, Text } from '@lib/skin/layout';
import { ListItem } from '@lib/skin/ui';
import { View } from 'react-native';

import type { WaterfallStep } from '../../domain/ci/ciView';
import { formatDuration } from '../../domain/figures';
import { dotStatusOf, StatusDot } from '../shared/StatusDot';

export const COMMANDS_NOT_KEPT = 'Commands are kept for the newest 10 runs only, so the report stays under 3 MB. This run is older: its steps keep their times, not their commands.';

const ms = (value: number) => (value < 1000 ? `${value}ms` : formatDuration(value / 1000));

function IdleBusy({ step, testID }: { step: WaterfallStep; testID: string }) {
  const { colors } = useSkinTheme();
  if (step.idleS === null || step.busyS === null) {
    return <Text variant="muted" testID={`${testID}-NoSample`}>No sampler reading for this step, so idle and busy time are unknown.</Text>;
  }
  const total = Math.max(1, step.busyS + step.idleS);
  return (
    <Stack gap="xs" testID={`${testID}-IdleBusy`}>
      <View style={{ flexDirection: 'row', height: 8, borderRadius: 4, overflow: 'hidden', backgroundColor: colors.translucentFill }}>
        <View style={{ width: `${(step.busyS / total) * 100}%`, backgroundColor: colors.accentBlue }} />
        <View style={{ width: `${(step.idleS / total) * 100}%`, backgroundColor: colors.textMuted }} />
      </View>
      <Text variant="small" testID={`${testID}-IdleBusyText`}>
        {`busy ${formatDuration(step.busyS)} · idle ${formatDuration(step.idleS)}${step.saturatedS === null ? '' : ` · saturated ${formatDuration(step.saturatedS)}`}`}
      </Text>
    </Stack>
  );
}

/** What a picked step did: its place on the run's clock, idle against busy time, and the commands it ran. */
export function StepPanel({ step, commandsKept, testsLabel = null, onOpenTests, testID }: { step: WaterfallStep | null; commandsKept: boolean; testsLabel?: string | null; onOpenTests?: () => void; testID: string }) {
  if (step === null) {
    return (
      <Stack gap="sm" padding="md" radius="md" surface="group" testID={testID}>
        <Text variant="muted" testID={`${testID}-Hint`}>Pick a step to see its commands and idle time.</Text>
      </Stack>
    );
  }
  return (
    <Stack gap="sm" padding="md" radius="md" surface="group" testID={testID}>
      <Row gap="sm" align="center">
        <StatusDot status={dotStatusOf(step.conclusion)} />
        <Text variant="strong" grow testID={`${testID}-Name`}>{step.name}</Text>
      </Row>
      <Text variant="muted">{step.job}</Text>
      <Text variant="small" testID={`${testID}-Timing`}>{`Starts at +${formatDuration(step.startS)}, takes ${formatDuration(step.durationS)}`}</Text>
      <IdleBusy step={step} testID={testID} />
      {testsLabel && onOpenTests ? (
        <ListItem variant="grouped" showChevron accessibilityLabel={testsLabel} onPress={onOpenTests} testID={`${testID}-Tests`}>
          <Text variant="small">{testsLabel}</Text>
        </ListItem>
      ) : null}
      <Text variant="muted" caps>Commands</Text>
      {!commandsKept ? (
        <Text variant="muted" testID={`${testID}-NotKept`}>{COMMANDS_NOT_KEPT}</Text>
      ) : step.commands.length === 0 ? (
        <Text variant="muted" testID={`${testID}-NoCommands`}>No command was recorded for this step.</Text>
      ) : (
        step.commands.map((command, i) => (
          <Row key={`${command.command}-${i}`} gap="sm" align="start" testID={`${testID}-Command-${i}`}>
            <Stack fill gap="none">
              <Text variant="code" numberOfLines={2}>{command.command}</Text>
              <Text variant="muted">{`${command.category}${command.outcome === null ? '' : ` · ${command.outcome}`}`}</Text>
            </Stack>
            <Text variant="small">{ms(command.durationMs)}</Text>
          </Row>
        ))
      )}
    </Stack>
  );
}
