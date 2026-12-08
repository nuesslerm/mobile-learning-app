import { Row, Stack } from '@lib/skin/layout';
import { Badge, Card, CardContent, CardHeader, Text } from '@lib/skin/ui';

import { formatDelta, formatNumber, verdictTone, worstFirst } from '../../domain/perf/perfView';
import type { Regression } from '../../domain/perf/perfReportSchema';

export function PerfRegressionsTable({ regressions, baselineSha }: { regressions: Regression[]; baselineSha: string | null }) {
  return (
    <Card testID="PerfRegressionsTable">
      <CardHeader>
        <Text variant="large">{baselineSha === null ? 'Versus baseline' : `Versus baseline ${baselineSha}`}</Text>
      </CardHeader>
      <CardContent gap="xs">
        {regressions.length === 0 ? (
          <Text variant="muted" testID="PerfRegressionsTable-Empty">No earlier run to compare against.</Text>
        ) : (
          <>
            <Row gap="sm" testID="PerfRegressionsTable-Header">
              <Text variant="muted" caps grow>Metric</Text>
              <Text variant="muted" caps>Base</Text>
              <Text variant="muted" caps>Now</Text>
              <Text variant="muted" caps>Delta</Text>
              <Text variant="muted" caps>Verdict</Text>
            </Row>
            {worstFirst(regressions).map((r) => (
              <Row key={r.metric} gap="sm" align="center" testID={`PerfRegression-${r.metric}`}>
                <Stack fill><Text variant="small">{r.metric}</Text></Stack>
                <Text variant="small" testID={`PerfRegression-${r.metric}-Baseline`}>{formatNumber(r.baseline)}</Text>
                <Text variant="small" testID={`PerfRegression-${r.metric}-Value`}>{formatNumber(r.value)}</Text>
                <Text variant="small" testID={`PerfRegression-${r.metric}-Delta`}>{formatDelta(r.delta_pct)}</Text>
                <Badge label={r.verdict} tone={verdictTone(r.verdict)} testID={`PerfRegression-${r.metric}-Verdict`} />
              </Row>
            ))}
          </>
        )}
      </CardContent>
    </Card>
  );
}
