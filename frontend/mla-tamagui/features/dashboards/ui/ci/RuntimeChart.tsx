import { Logger } from '@lib/logging';
import type { CiReportRun } from '@db/ci-store';
import { BarChart, Card, CardContent } from '@lib/skin/ui';
import { router } from 'expo-router';

import { historyTiles, runtimeBars } from '../../domain/ci/ciView';
import { formatDuration } from '../../domain/figures';

const minutes = (m: number) => formatDuration(m * 60);
const axisMinutes = (m: number) => (m >= 60 ? `${Math.floor(m / 60)}h${m % 60 === 0 ? '' : ` ${Math.round(m % 60)}m`}` : `${Math.round(m)}m`);

/** Each run's wall time as a bar, failed runs in the warning colour, with the window's average as a rule; a bar opens its run. */
export function RuntimeChart({ runs, compact }: { runs: readonly CiReportRun[]; compact: boolean }) {
  const bars = runtimeBars(runs, compact ? 20 : 40);
  const average = historyTiles(runs).averageWallS;
  return (
    <Card testID="CiRuntime">
      <CardContent gap="sm">
        <BarChart
          data={bars.map((b) => ({
            label: b.label,
            value: b.minutes,
            color: b.failed ? 'warning' : 'primary',
            onPress: () => {
              Logger.info('dashboards.ci.runtime_bar_opened', { runId: b.runId });
              router.push(`/dashboards/ci/run/${b.runId}`);
            },
          }))}
          header={{ title: 'Runtime per run', value: average === null ? '-' : formatDuration(average), caption: `Average wall time of ${bars.length} runs` }}
          formatValue={minutes}
          formatAxis={axisMinutes}
          thresholds={average === null ? [] : [{ value: average / 60, label: 'Average' }]}
          xLabels={bars.length > 0 ? { start: `run ${bars[0]!.label}`, end: `run ${bars[bars.length - 1]!.label}` } : undefined}
          summary={`${bars.length} runs, oldest first; ${bars.filter((b) => b.failed).length} failed (amber). Press a bar to open the run.`}
          height={compact ? 140 : 180}
          emptyLabel="No timed run in this window."
          testID="CiRuntime-Chart"
        />
      </CardContent>
    </Card>
  );
}
