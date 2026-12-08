import { Row, Stack } from '@lib/skin/layout';
import { Card, CardContent, CardHeader, Text } from '@lib/skin/ui';

import { formatNumber } from '../../domain/perf/perfView';
import type { FrameSeries } from '../../domain/perf/perfReportSchema';

function Figure({ label, value, testID }: { label: string; value: string; testID: string }) {
  return (
    <Stack fill gap="xs" testID={testID}>
      <Text variant="muted" caps>{label}</Text>
      <Text variant="strong">{value}</Text>
    </Stack>
  );
}

export function PerfFramesPanel({ frames }: { frames: FrameSeries | null }) {
  return (
    <Card testID="PerfFramesPanel">
      <CardHeader><Text variant="large">Frames</Text></CardHeader>
      <CardContent gap="md">
        {frames === null ? (
          <Text variant="muted" testID="PerfFramesPanel-Empty">No frame data for this run.</Text>
        ) : (
          <Row gap="md" wrap testID="PerfFramesPanel-Figures">
            <Figure label="p50" value={`${formatNumber(frames.p50_ms)} ms`} testID="PerfFrames-p50" />
            <Figure label="p95" value={`${formatNumber(frames.p95_ms)} ms`} testID="PerfFrames-p95" />
            <Figure label="p99" value={`${formatNumber(frames.p99_ms)} ms`} testID="PerfFrames-p99" />
            <Figure label="Jank" value={`${formatNumber(frames.janky_pct)}%`} testID="PerfFrames-jank" />
          </Row>
        )}
      </CardContent>
    </Card>
  );
}
