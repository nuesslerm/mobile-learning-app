import { SegmentedControl } from '@lib/skin/ui';
import { Logger } from '@lib/logging';

import type { RunnerChoice } from '../domain/ports';
import { useRunnerSettingStore } from '../state/runnerSettingStore';
import { SettingBlock } from './SettingBlock';

const CHOICES: { value: RunnerChoice; label: string }[] = [
  { value: 'device', label: 'This device' },
  { value: 'backend', label: 'Server' },
];

/** Where Run Local executes. Only Python runs on the device; every other language goes to the backend whatever this says. */
export function RunnerSettingRow() {
  const runner = useRunnerSettingStore((s) => s.runner);
  const setRunner = useRunnerSettingStore((s) => s.setRunner);
  return (
    <SettingBlock id="LeetcodeListRunner" title="Run code" hint="On this device runs Python with no network. Other languages run on the server.">
      <SegmentedControl
        testID="LeetcodeListRunner"
        options={CHOICES}
        value={runner}
        onChange={(value) => {
          Logger.info('leetcode.list.runner_tap', { runner: value });
          setRunner(value as RunnerChoice);
        }}
      />
    </SettingBlock>
  );
}
