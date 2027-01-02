import type { Breakpoint } from '@lib/skin';
import { Stack, Text } from '@lib/skin/layout';
import { ScreenScroll } from '@lib/skin/ui';

import { aggregatesFor, cacheBars, compilerRows, runsIn, runStamps } from '../../domain/ci/ciView';
import { isWhole, stripOf, windowOf } from '../../domain/timeWindow';
import { useCiReport } from '../../state/ciQueries';
import { Columns, PageColumn } from '../shared/layout';
import { ReportState } from '../shared/StatusCard';
import { WindowControl, type WindowPick } from '../shared/WindowControl';

import { CacheCard } from './CacheCard';
import { CompilerCard } from './CompilerCard';
import { RunHistory, RunTiles } from './RunHistory';
import { RuntimeChart } from './RuntimeChart';
import { StepLeaderboard } from './StepLeaderboard';

/** The runs of the picked window over time: how long they and their steps took. A run opens its page. */
export function CiHistory({ window: pick, onWindow, breakpoint }: { window: WindowPick; onWindow: (pick: WindowPick) => void; breakpoint: Breakpoint }) {
  const result = useCiReport();
  const wide = breakpoint === 'wide';
  const compact = breakpoint === 'compact';
  return (
    <ReportState result={result} label="CI" testID="CiHistory">
      {(doc) => {
        const strip = stripOf(runStamps(doc));
        const window = windowOf(strip, pick.range);
        const runs = runsIn(doc, window);
        const aggregates = aggregatesFor(doc, window, isWhole(strip, pick.range));
        return (
          <Stack fill testID="CiHistory-Content">
            <Stack paddingX="lg" paddingTop="sm" paddingBottom="sm">
              <PageColumn>
                <WindowControl strip={strip} pick={pick} onPick={onWindow} compact={compact} noun="runs" testID="CiWindow" />
              </PageColumn>
            </Stack>
            <ScreenScroll testID="DashboardsTabsScreen-ScrollView">
              <Stack gap="md" paddingX="lg" paddingBottom="lg">
                <PageColumn>
                  {runs.length === 0 ? (
                    <Text variant="muted" testID="CiHistory-Empty">No CI run in this window.</Text>
                  ) : (
                    <Stack gap="md">
                      <RunTiles runs={runs} />
                      <Columns wide={wide}>
                        <RuntimeChart runs={runs} compact={compact} />
                        <CacheCard bars={cacheBars(doc)} />
                      </Columns>
                      <CompilerCard rows={compilerRows(doc)} />
                      <StepLeaderboard aggregates={aggregates} wide={wide} />
                      <RunHistory runs={runs} />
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
