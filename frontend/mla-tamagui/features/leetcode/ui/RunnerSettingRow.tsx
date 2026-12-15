import { useSkinTheme } from '@lib/skin';
import { Stack } from '@lib/skin/layout';
import { Button, Text } from '@lib/skin/ui';
import { View } from 'react-native';
import { Logger } from '@lib/logging';

import type { RunnerChoice } from '../domain/ports';
import { useRunnerSettingStore } from '../state/runnerSettingStore';

const CHOICES: { value: RunnerChoice; label: string }[] = [
  { value: 'backend', label: 'Server' },
  { value: 'device', label: 'This device' },
];

/**
 * Where Run Local executes. Only Python runs on the device; every other language goes to the backend whatever this says.
 * Two buttons, not a toggle group: the group drew an empty box on the Android emulator (the hosted `local-run` could not find its items).
 */
export function RunnerSettingRow() {
  const { colors } = useSkinTheme();
  const runner = useRunnerSettingStore((s) => s.runner);
  const setRunner = useRunnerSettingStore((s) => s.setRunner);
  return (
    <View testID="LeetcodeListRunnerRow" style={{ gap: 10, marginTop: 13, marginHorizontal: 18, paddingHorizontal: 14, paddingVertical: 13, borderRadius: 9, borderWidth: 1, borderColor: colors.borderSubtle, backgroundColor: colors.bgBase }}>
      <Stack>
        <Text variant="strong" testID="LeetcodeListRunnerLabel">
          Run code
        </Text>
        <Text variant="muted" testID="LeetcodeListRunnerHint">
          On this device runs Python with no network. Other languages run on the server.
        </Text>
      </Stack>
      <View role="radiogroup" accessibilityLabel="Where Run Local runs" testID="LeetcodeListRunner" style={{ flexDirection: 'row', gap: 7 }}>
        {CHOICES.map(({ value, label }) => (
          <Stack fill key={value}><Button label={label} selected={runner === value}
            // a radio with its checked state: React Native maps these to the screen reader's role and state (it has no aria-pressed)
            testID={value === 'backend' ? 'LeetcodeListRunnerBackend' : 'LeetcodeListRunnerDevice'}
            onPress={() => {
              // the chosen one tapped again keeps the choice; the tap is logged either way, so a test sees that it reached the screen
              Logger.info('leetcode.list.runner_tap', { runner: value });
              if (runner !== value) setRunner(value);
            }} /></Stack>
        ))}
      </View>
    </View>
  );
}
