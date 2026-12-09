import { Row, Stack } from '@lib/skin/layout';
import { Badge, Card, CardContent, Text } from '@lib/skin/ui';

import type { JourneyTrend } from '../../domain/perf/perfView';
import { formatNumber } from '../../domain/period';

import { RunBars } from './RunBars';

function Legend({ trend }: { trend: JourneyTrend }) {
  const parts = [
    trend.average === null ? null : `avg ${formatNumber(trend.average)} ms`,
    trend.previousAverage === null ? 'no previous window' : `previous ${formatNumber(trend.previousAverage)} ms (dotted)`,
    trend.band === null ? 'typical range needs 3 runs' : `typical ${formatNumber(trend.band.low, 0)} to ${formatNumber(trend.band.high, 0)} ms`,
  ].filter((p): p is string => p !== null);
  return <Text variant="muted" testID={`PerfJourney-${trend.key}-Legend`}>{parts.join(' · ')}</Text>;
}

export function JourneyTrendCard({ trend }: { trend: JourneyTrend }) {
  const id = `PerfJourney-${trend.key}`;
  return (
    <Card testID={id}>
      <CardContent gap="sm">
        <Row align="center" gap="sm">
          <Text variant="strong" grow>{trend.journey}</Text>
          <Text variant="muted">{`${trend.frames} frames`}</Text>
          {trend.ranked ? null : <Badge label="too short to rank" tone="muted" testID={`${id}-Short`} />}
        </Row>
        {trend.runs.length === 0 ? (
          <Text variant="muted" testID={`${id}-NoRuns`}>No run of this journey in the period.</Text>
        ) : (
          <Stack gap="xs">
            <Text variant="muted" caps>{`Frame p95 per run (${trend.runs.length})`}</Text>
            <RunBars trend={trend} testID={`${id}-Bars`} />
            <Legend trend={trend} />
          </Stack>
        )}
      </CardContent>
    </Card>
  );
}
