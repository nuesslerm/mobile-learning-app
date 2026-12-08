import { Row, Stack } from '@lib/skin/layout';
import { Card, CardContent, CardHeader, Text, TimeSeriesChart } from '@lib/skin/ui';

import { formatNumber } from '../../domain/perf/perfView';
import type { TrendPoint } from '../../domain/perf/perfReportSchema';

export function PerfTrendPanel({ trend }: { trend: Record<string, TrendPoint[]> }) {
  const metrics = Object.keys(trend).sort();
  return (
    <Card testID="PerfTrendPanel">
      <CardHeader><Text variant="large">Trend over the last runs</Text></CardHeader>
      <CardContent gap="sm">
        {metrics.length === 0 ? (
          <Text variant="muted" testID="PerfTrendPanel-Empty">No earlier runs to trend.</Text>
        ) : (
          metrics.map((metric) => {
            const points = trend[metric] ?? [];
            const first = points[0];
            const last = points[points.length - 1];
            return (
              <Row key={metric} gap="md" align="center" testID={`PerfTrend-${metric}`}>
                <Stack fill>
                  <Text variant="small">{metric}</Text>
                  <Text variant="muted" testID={`PerfTrend-${metric}-Range`}>
                    {`${points.length} runs: ${formatNumber(first?.value ?? null)} to ${formatNumber(last?.value ?? null)}`}
                  </Text>
                </Stack>
                <Stack fill>
                  <TimeSeriesChart
                    series={[{ key: metric, points: points.map((p) => ({ t: p.recorded_at, v: p.value })) }]}
                    height={44}
                    emptyLabel="No samples."
                    testID={`PerfTrendChart-${metric}`}
                  />
                </Stack>
              </Row>
            );
          })
        )}
      </CardContent>
    </Card>
  );
}
