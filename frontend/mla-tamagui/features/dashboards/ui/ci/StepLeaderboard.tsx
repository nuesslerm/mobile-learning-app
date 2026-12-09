import { Logger } from '@lib/logging';
import type { CiStepAggregate } from '@db/ci-store';
import { Row, Stack } from '@lib/skin/layout';
import { Badge, Button, Card, CardContent, Chip, SegmentedControl, Separator, Sparkline, Text } from '@lib/skin/ui';
import { router } from 'expo-router';
import { useState, type ReactNode } from 'react';
import { Pressable, View } from 'react-native';

import { leaderboard, LOW_SIGNAL_S, type LeaderRow, type LeaderSort } from '../../domain/ci/ciView';
import { stepRouteId } from '../../domain/ci/stepView';
import { formatDelta, formatDuration } from '../../domain/figures';
import { CardTitle } from '../shared/StatusCard';

const PAGE = 20;
const SORTS = [{ value: 'change', label: 'Change' }, { value: 'p95', label: 'p95' }] as const;

const secs = (v: number | null) => (v === null ? '-' : formatDuration(v));
const change = (row: LeaderRow) => (row.changePct === null ? '-' : formatDelta(row.changePct));
const previousToCurrent = (row: LeaderRow) => `${secs(row.previousP50)} → ${secs(row.currentP50)}`;
const caption = (row: LeaderRow) => `time per run, last ${row.trend.length}`;

function openStep(row: LeaderRow) {
  Logger.info('dashboards.ci.step_opened', { key: row.key });
  router.push(`/dashboards/ci/step/${stepRouteId(row.key)}`);
}

/** The trend line with what it plots under it. */
function Trend({ row, id }: { row: LeaderRow; id: string }) {
  return (
    <Stack gap="none" align="end">
      <Sparkline values={row.trend.map((p) => p.secs)} accessibilityLabel={`${row.step}: ${caption(row)} runs`} testID={`${id}-Spark`} />
      <Text variant="small" testID={`${id}-SparkCaption`}>{caption(row)}</Text>
    </Stack>
  );
}

function Parts({ row, id }: { row: LeaderRow; id: string }) {
  const n = row.children?.length ?? 0;
  return n === 0 ? null : <Badge label={`${n} units`} tone="muted" testID={`${id}-Parts`} />;
}

function Cell({ width, children, end }: { width: number; children: ReactNode; end?: boolean }) {
  return <View style={{ width, alignItems: end ? 'flex-end' : 'flex-start' }}>{children}</View>;
}

function WideRow({ row, id }: { row: LeaderRow; id: string }) {
  return (
    <Row gap="md" align="center" paddingY="xs">
      <Stack fill gap="none">
        <Row gap="sm" align="center">
          <Text variant="strong" numberOfLines={1} testID={`${id}-Step`}>{row.step}</Text>
          {row.lowSignal ? <Badge label="low signal" tone="muted" testID={`${id}-LowSignal`} /> : null}
          <Parts row={row} id={id} />
        </Row>
        <Text variant="muted" numberOfLines={1}>{row.job}</Text>
      </Stack>
      <Cell width={36} end><Text variant="small" testID={`${id}-N`}>{String(row.n)}</Text></Cell>
      <Cell width={72} end><Text variant="small" testID={`${id}-P50`}>{secs(row.p50)}</Text></Cell>
      <Cell width={72} end><Text variant="small" testID={`${id}-P95`}>{secs(row.p95)}</Text></Cell>
      <Cell width={150} end><Text variant="small" testID={`${id}-Prev`}>{previousToCurrent(row)}</Text></Cell>
      <Cell width={64} end><Text variant="strong" testID={`${id}-Change`}>{change(row)}</Text></Cell>
      <Cell width={96} end><Trend row={row} id={id} /></Cell>
    </Row>
  );
}

function NarrowRow({ row, id }: { row: LeaderRow; id: string }) {
  return (
    <Stack gap="xs" paddingY="xs">
      <Row gap="sm" align="center">
        <Text variant="strong" grow numberOfLines={1} testID={`${id}-Step`}>{row.step}</Text>
        <Parts row={row} id={id} />
        <Text variant="strong" testID={`${id}-Change`}>{change(row)}</Text>
      </Row>
      <Row gap="sm" align="center">
        <Stack fill gap="none">
          <Text variant="muted" numberOfLines={1}>{row.job}</Text>
          <Text variant="small" testID={`${id}-Prev`}>{`p50 ${previousToCurrent(row)}`}</Text>
          <Text variant="muted">
            <Text variant="muted" testID={`${id}-P95`}>{`p95 ${secs(row.p95)}`}</Text>
            {` · n ${row.n}`}
          </Text>
        </Stack>
        <Stack gap="xs" align="end">
          <Trend row={row} id={id} />
          {row.lowSignal ? <Badge label="low signal" tone="muted" testID={`${id}-LowSignal`} /> : null}
        </Stack>
      </Row>
    </Stack>
  );
}

/** Steps by how much their p50 moved between the older and the newer half of the window, or by p95; short steps behind a toggle. */
export function StepLeaderboard({ aggregates, wide }: { aggregates: readonly CiStepAggregate[]; wide: boolean }) {
  const [sort, setSort] = useState<LeaderSort>('change');
  const [showLow, setShowLow] = useState(false);
  const [limit, setLimit] = useState(PAGE);
  const board = leaderboard(aggregates, sort, showLow);
  const shown = board.rows.slice(0, limit);
  return (
    <Card testID="CiLeaderboard">
      <CardTitle>Steps</CardTitle>
      <CardContent gap="sm">
        <Text variant="muted">p50 of the older half of the window against the newer half; the line is each run's time. Tap a step for its breakdown.</Text>
        <Row gap="sm" align="center" wrap>
          <SegmentedControl
            options={SORTS}
            value={sort}
            size="compact"
            onChange={(v) => { Logger.info('dashboards.ci.leader_sorted', { sort: v }); setSort(v === 'p95' ? 'p95' : 'change'); }}
            testID="CiLeaderboard-Sort"
          />
          <Chip
            label={`${showLow ? 'Hide' : 'Show'} ${board.lowSignal} short steps`}
            size="sm"
            selected={showLow}
            onPress={() => { Logger.info('dashboards.ci.low_signal_toggled', { show: !showLow }); setShowLow(!showLow); }}
            testID="CiLeaderboard-LowSignal"
          />
        </Row>
        <Text variant="muted" testID="CiLeaderboard-Note">
          {showLow ? `Short steps (previous p50 under ${LOW_SIGNAL_S}s or none) are marked low signal.` : `${board.lowSignal} steps with a previous p50 under ${LOW_SIGNAL_S}s, or none, are hidden: their change in percent is noise.`}
        </Text>
        {wide ? (
          <Row gap="md" align="center">
            <Text variant="muted" caps grow>Job / step</Text>
            <Cell width={36} end><Text variant="muted" caps>n</Text></Cell>
            <Cell width={72} end><Text variant="muted" caps>p50</Text></Cell>
            <Cell width={72} end><Text variant="muted" caps>p95</Text></Cell>
            <Cell width={150} end><Text variant="muted" caps>p50 before → now</Text></Cell>
            <Cell width={64} end><Text variant="muted" caps>Change</Text></Cell>
            <Cell width={96} end><Text variant="muted" caps>Trend</Text></Cell>
          </Row>
        ) : null}
        {shown.length === 0 ? <Text variant="muted" testID="CiLeaderboard-Empty">No timed step in this window.</Text> : null}
        {shown.map((row, i) => (
          <Stack key={row.key} gap="xs">
            {i === 0 ? null : <Separator />}
            <Pressable accessibilityRole="button" accessibilityLabel={`Open ${row.step}, ${row.job}`} onPress={() => openStep(row)} testID={`CiLeader-${i}`}>
              {wide ? <WideRow row={row} id={`CiLeader-${i}`} /> : <NarrowRow row={row} id={`CiLeader-${i}`} />}
            </Pressable>
          </Stack>
        ))}
        {board.rows.length > limit ? (
          <Button label={`Show ${Math.min(PAGE, board.rows.length - limit)} more of ${board.rows.length - limit}`} emphasis="plain" onPress={() => setLimit(limit + PAGE)} testID="CiLeaderboard-More" />
        ) : null}
      </CardContent>
    </Card>
  );
}
