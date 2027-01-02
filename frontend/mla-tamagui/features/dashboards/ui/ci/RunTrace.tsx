import { Logger } from '@lib/logging';
import type { CiReportRun } from '@db/ci-store';
import { Text } from '@lib/skin/layout';
import { Card, CardContent, LaneChart } from '@lib/skin/ui';
import { useState } from 'react';

import { slowestJob, waterfallOf } from '../../domain/ci/ciView';
import { runTrace } from '../../domain/ci/stepView';
import { formatDuration } from '../../domain/figures';
import { formatClock } from '../../domain/timeWindow';
import { CardTitle } from '../shared/StatusCard';


/** The run as lanes on its clock: every job, then the steps of the opened job; a job bar opens that job, a step bar picks the step. */
export function RunTrace({ run, onStep, openedJob = null, selectedStep = null, title = 'Trace' }: { title?: string; run: CiReportRun; onStep: (stepKey: string) => void; openedJob?: string | null; selectedStep?: string | null }) {
  const [opened, setOpened] = useState<string | null>(() => openedJob ?? slowestJob(waterfallOf(run)));
  const trace = runTrace(run, opened);
  if (trace.segments.length === 0) return null;
  return (
    <Card testID="CiRunTrace">
      <CardTitle>{title}</CardTitle>
      <CardContent gap="sm">
        <Text variant="muted" testID="CiRunTrace-Opened">{opened ? `Jobs, then the steps of ${opened}. Tap a job to open it.` : 'Tap a job to open its steps.'}</Text>
        <LaneChart
          key={opened ?? 'none'}
          lanes={trace.lanes}
          segments={trace.segments}
          formatTime={formatClock}
          formatDuration={formatDuration}
          laneHeight={22}
          selectedKey={selectedStep && selectedStep.startsWith(`${opened ?? ''}#`) ? `step:${selectedStep}` : undefined}
          onSegmentPress={(s) => {
            if (s.key.startsWith('job:')) {
              const job = s.key.slice(4);
              Logger.info('dashboards.ci_run.trace_job_opened', { job });
              setOpened(job);
            } else {
              onStep(s.key.slice(5));
            }
          }}
          testID="CiRunTrace-Chart"
        />
      </CardContent>
    </Card>
  );
}
