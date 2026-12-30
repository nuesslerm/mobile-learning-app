import { Logger } from '@lib/logging';
import { useBreakpoint } from '@lib/skin';
import { Stack, Text } from '@lib/skin/layout';
import { Button } from '@lib/skin/ui';
import { router } from 'expo-router';

import { useRunPage } from '../../../state/ciQueries';
import { ReportState } from '../../shared/StatusCard';

import { RunAnswers } from './RunAnswers';
import { RunHeadline } from './RunHeadline';
import { RunTimeline } from './RunTimeline';

export function StepsLink({ runId }: { runId: string }) {
  return (
    <Button
      label="Steps, commands and tests of this run"
      emphasis="plain"
      onPress={() => {
        Logger.info('dashboards.ci_run.steps_opened', { runId });
        router.push(`/dashboards/ci/steps/${runId}`);
      }}
      testID="RunView-Steps"
    />
  );
}

/** One run: its result, why it ran, where the time went, what the cache did, and every job on one time axis. */
export function RunView({ runId, openedJob = null }: { runId: string; openedJob?: string | null }) {
  const breakpoint = useBreakpoint();
  const result = useRunPage(runId);
  if (result?.status === 'unreachable' && result.reason.endsWith('http_404')) {
    return (
      <Stack gap="sm" testID="RunView-Missing">
        <Text variant="muted">{`Run ${runId} has no page: only the newest runs keep one.`}</Text>
        <StepsLink runId={runId} />
      </Stack>
    );
  }
  return (
    <ReportState result={result} label="run" testID="RunView">
      {(page) => (
        <Stack gap="md" testID="RunView">
          <RunHeadline page={page} />
          <RunAnswers page={page} wide={breakpoint === 'wide'} />
          <RunTimeline page={page} compact={breakpoint !== 'wide'} openedJob={openedJob} />
          <StepsLink runId={runId} />
        </Stack>
      )}
    </ReportState>
  );
}
