import { Logger } from '@lib/logging';
import { useBreakpoint } from '@lib/skin';
import { Row, Stack, Text } from '@lib/skin/layout';
import { Button } from '@lib/skin/ui';
import { router } from 'expo-router';
import { Linking } from 'react-native';

import { runLogsUrl } from '../../../domain/ci/runAnswers';
import { useRunPage } from '../../../state/ciQueries';
import { ReportState } from '../../shared/StatusCard';

import { RunAnswers } from './RunAnswers';
import { RunFailures } from './RunFailures';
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

function GitHubLink({ runId }: { runId: string }) {
  return (
    <Button
      label="Logs on GitHub"
      emphasis="plain"
      onPress={() => {
        Logger.info('dashboards.ci_run.github_opened', { runId });
        Linking.openURL(runLogsUrl(runId)).catch((error: unknown) => Logger.withError(error).warn('dashboards.ci_run.github_open_failed'));
      }}
      testID="RunView-GitHub"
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
          <RunFailures page={page} />
          <RunAnswers page={page} wide={breakpoint === 'wide'} />
          <RunTimeline page={page} compact={breakpoint !== 'wide'} openedJob={openedJob} />
          <Row gap="sm" wrap>
            <StepsLink runId={runId} />
            <GitHubLink runId={runId} />
          </Row>
        </Stack>
      )}
    </ReportState>
  );
}
