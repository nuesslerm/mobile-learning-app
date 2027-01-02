import { Logger } from '@lib/logging';
import { backTo } from '@lib/navigation';
import { Stack } from '@lib/skin/layout';
import { ScreenHeader, ScreenScroll } from '@lib/skin/ui';

import { PageColumn } from '../shared/layout';

import { RunView } from './run/RunView';

export function CiRunScreen({ runId, openedJob = null }: { runId: string; openedJob?: string | null }) {
  return (
    <Stack fill surface="base" testID="CiRunScreen">
      <ScreenHeader
        glass
        testID="CiRunScreenHeader"
        title={`Run ${runId}`}
        onBack={() => {
          Logger.info('dashboards.ci_run.back', { to: '/dashboards/ci' });
          backTo('/dashboards/ci');
        }}
      />
      <ScreenScroll testID="CiRunScreen-ScrollView">
        <Stack paddingX="lg" paddingBottom="lg">
          <PageColumn><RunView runId={runId} openedJob={openedJob} /></PageColumn>
        </Stack>
      </ScreenScroll>
    </Stack>
  );
}
