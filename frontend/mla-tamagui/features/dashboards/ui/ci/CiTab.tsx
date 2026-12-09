import { Row, Stack } from '@lib/skin/layout';
import { ScreenScroll, Text } from '@lib/skin/ui';

import { aggregatesFor, cacheBars, runsIn, runStamps } from '../../domain/ci/ciView';
import { isWhole, stripOf, windowOf, type BucketRange } from '../../domain/timeWindow';
import { useCiReport } from '../../state/ciQueries';
import { PageColumn, useWide } from '../shared/layout';
import { ReportState } from '../shared/StatusCard';
import { WindowStrip } from '../shared/WindowStrip';

import { CacheCard } from './CacheCard';
import { RunHistory, RunTiles } from './RunHistory';
import { StepLeaderboard } from './StepLeaderboard';

/** The step leaderboard and the run history of the picked window; a run opens its detail. */
export function CiTab({ range, onRange }: { range: BucketRange | null; onRange: (range: BucketRange | null) => void }) {
  const result = useCiReport();
  const wide = useWide();
  return (
    <ReportState result={result} label="CI" testID="CiTab">
      {(doc) => {
        const strip = stripOf(runStamps(doc));
        const window = windowOf(strip, range);
        const runs = runsIn(doc, window);
        const aggregates = aggregatesFor(doc, window, isWhole(strip, range));
        return (
          <Stack fill testID="CiTab-Content">
            <Stack paddingX="lg" paddingBottom="sm">
              <PageColumn>
                <WindowStrip strip={strip} range={range} onChange={onRange} noun="runs" testID="CiWindow" />
              </PageColumn>
            </Stack>
            <ScreenScroll testID="DashboardsTabsScreen-ScrollView">
              <Stack gap="md" paddingX="lg" paddingBottom="lg">
                <PageColumn>
                  {runs.length === 0 ? (
                    <Text variant="muted" testID="CiTab-Empty">No CI run in this window.</Text>
                  ) : (
                    <Stack gap="md">
                      <RunTiles runs={runs} />
                      <StepLeaderboard aggregates={aggregates} wide={wide} />
                      {wide ? (
                        <Row gap="md" align="start">
                          <Stack fill><RunHistory runs={runs} /></Stack>
                          <Stack fill><CacheCard bars={cacheBars(doc)} /></Stack>
                        </Row>
                      ) : (
                        <Stack gap="md">
                          <RunHistory runs={runs} />
                          <CacheCard bars={cacheBars(doc)} />
                        </Stack>
                      )}
                    </Stack>
                  )}
                </PageColumn>
              </Stack>
            </ScreenScroll>
          </Stack>
        );
      }}
    </ReportState>
  );
}
