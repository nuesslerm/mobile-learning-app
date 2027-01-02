import type { Breakpoint } from '@lib/skin';
import { Logger } from '@lib/logging';
import { Stack, Text } from '@lib/skin/layout';
import { ScreenScroll, SegmentedControl } from '@lib/skin/ui';
import { useState } from 'react';
import { View } from 'react-native';

import { newestRun } from '../../domain/ci/runAnswers';
import { useRunIndex } from '../../state/ciQueries';
import { PageColumn } from '../shared/layout';
import { ReportState } from '../shared/StatusCard';
import type { WindowPick } from '../shared/WindowControl';

import { CiHistory } from './CiHistory';
import { RunPicker } from './run/RunPicker';
import { RunView } from './run/RunView';

const PARTS = [
  { value: 'run', label: 'One run' },
  { value: 'history', label: 'Over time' },
] as const;

function OneRun({ breakpoint }: { breakpoint: Breakpoint }) {
  const result = useRunIndex();
  const [picked, setPicked] = useState<string | null>(null);
  return (
    <ReportState result={result} label="run" testID="CiRuns">
      {(index) => {
        const runId = picked ?? newestRun(index)?.runId;
        return (
          <ScreenScroll testID="DashboardsTabsScreen-ScrollView">
            <Stack paddingX="lg" paddingBottom="lg">
              <PageColumn>
                {runId === undefined ? (
                  <Text variant="muted" testID="CiRuns-Empty">No run has been recorded yet.</Text>
                ) : (
                  <Stack gap="md">
                    <RunPicker runs={index.runs} picked={runId} onPick={setPicked} most={breakpoint === 'compact' ? 20 : 50} />
                    <RunView key={runId} runId={runId} />
                  </Stack>
                )}
              </PageColumn>
            </Stack>
          </ScreenScroll>
        );
      }}
    </ReportState>
  );
}

/** The newest run and what it did; the runs over time are one press away. */
export function CiTab({ window, onWindow, breakpoint }: { window: WindowPick; onWindow: (pick: WindowPick) => void; breakpoint: Breakpoint }) {
  const [part, setPart] = useState<string>('run');
  return (
    <Stack fill testID="CiTab">
      <Stack paddingX="lg" paddingY="sm">
        <PageColumn>
          <View style={breakpoint === 'compact' ? undefined : { width: 260 }}>
            <SegmentedControl
              options={PARTS}
              value={part}
              size="compact"
              onChange={(value) => {
                Logger.info('dashboards.ci.part_picked', { part: value });
                setPart(value);
              }}
              testID="CiPart"
            />
          </View>
        </PageColumn>
      </Stack>
      {part === 'run' ? <OneRun breakpoint={breakpoint} /> : <CiHistory window={window} onWindow={onWindow} breakpoint={breakpoint} />}
    </Stack>
  );
}
