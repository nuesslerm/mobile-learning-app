import { Row, Stack } from '@lib/skin/layout';
import { Card, CardContent, CardHeader, Text } from '@lib/skin/ui';

import { formatNumber } from '../../domain/perf/perfView';
import type { ProfileSample, ResourceSummary, SpanRow } from '../../domain/perf/perfReportSchema';

export function PerfProfilePanel({ profile }: { profile: ProfileSample[] }) {
  return (
    <Card testID="PerfProfilePanel">
      <CardHeader><Text variant="large">Screens and components</Text></CardHeader>
      <CardContent gap="xs">
        {profile.length === 0 ? (
          <Text variant="muted" testID="PerfProfilePanel-Empty">No React profile for this run.</Text>
        ) : (
          profile.map((p, i) => (
            <Row key={`${p.screen}-${p.interaction}-${p.component}-${i}`} gap="sm" testID={`PerfProfileRow-${i}`}>
              <Stack fill>
                <Text variant="small">{`${p.screen} / ${p.component}`}</Text>
                <Text variant="muted">{p.interaction}</Text>
              </Stack>
              <Text variant="small">{`${p.commits} commits`}</Text>
              <Text variant="small">{`${p.renders} renders`}</Text>
              <Text variant="small">{`${formatNumber(p.actual_ms)} ms`}</Text>
            </Row>
          ))
        )}
      </CardContent>
    </Card>
  );
}

export function PerfResourcesPanel({ resources }: { resources: ResourceSummary | null }) {
  const cells: [string, string][] = resources === null ? [] : [
    ['CPU avg', `${formatNumber(resources.cpu_avg)}%`],
    ['CPU p95', `${formatNumber(resources.cpu_p95)}%`],
    ['CPU max', `${formatNumber(resources.cpu_max)}%`],
    ['Mem avg', `${formatNumber(resources.mem_avg_mb, 0)} MB`],
    ['Mem peak', `${formatNumber(resources.mem_peak_mb, 0)} MB`],
    ['Swap peak', `${formatNumber(resources.swap_peak_mb, 0)} MB`],
  ];
  return (
    <Card testID="PerfResourcesPanel">
      <CardHeader><Text variant="large">Resources</Text></CardHeader>
      <CardContent>
        {resources === null ? (
          <Text variant="muted" testID="PerfResourcesPanel-Empty">No resource sampling for this run.</Text>
        ) : (
          <Row gap="md" wrap>
            {cells.map(([label, value]) => (
              <Stack key={label} testID={`PerfResource-${label}`}>
                <Text variant="muted" caps>{label}</Text>
                <Text variant="strong">{value}</Text>
              </Stack>
            ))}
          </Row>
        )}
      </CardContent>
    </Card>
  );
}

export function PerfSpansPanel({ spans }: { spans: SpanRow[] }) {
  return (
    <Card testID="PerfSpansPanel">
      <CardHeader><Text variant="large">Spans</Text></CardHeader>
      <CardContent gap="xs">
        {spans.length === 0 ? (
          <Text variant="muted" testID="PerfSpansPanel-Empty">No spans recorded for this run.</Text>
        ) : (
          spans.map((s) => (
            <Row key={s.span_id} gap="sm" paddingX={s.depth * 12} testID={`PerfSpan-${s.span_id}`}>
              <Text variant="code" grow>{s.name}</Text>
              <Text variant="muted">{s.kind}</Text>
              <Text variant="small">{`${formatNumber(s.duration_ms)} ms`}</Text>
            </Row>
          ))
        )}
      </CardContent>
    </Card>
  );
}
