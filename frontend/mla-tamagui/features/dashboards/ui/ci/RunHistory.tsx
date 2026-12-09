import { Logger } from '@lib/logging';
import type { CiReportRun } from '@db/ci-store';
import { Row, Stack } from '@lib/skin/layout';
import { Button, Card, CardContent, ListItem, Text } from '@lib/skin/ui';
import { router } from 'expo-router';
import { useState } from 'react';

import { historyTiles, runStatus } from '../../domain/ci/ciView';
import { formatDuration } from '../../domain/figures';
import { formatStamp } from '../../domain/timeWindow';
import { CardTitle } from '../shared/StatusCard';
import { StatusDot } from '../shared/StatusDot';

const PAGE = 15;

function HistoryTile({ label, value, testID }: { label: string; value: string; testID: string }) {
  return (
    <Stack gap="xs" padding="md" radius="md" surface="group" fill testID={testID}>
      <Text variant="muted" caps>{label}</Text>
      <Text variant="heading" testID={`${testID}-Value`}>{value}</Text>
    </Stack>
  );
}

export function RunTiles({ runs }: { runs: readonly CiReportRun[] }) {
  const tiles = historyTiles(runs);
  return (
    <Row gap="sm" wrap testID="CiTiles">
      <HistoryTile label="Runs" value={String(tiles.runs)} testID="CiTiles-runs" />
      <HistoryTile label="Average runtime" value={tiles.averageWallS === null ? '-' : formatDuration(tiles.averageWallS)} testID="CiTiles-average" />
      <HistoryTile label="Failed" value={String(tiles.failed)} testID="CiTiles-failed" />
    </Row>
  );
}

/** The window's runs, newest first, each opening its run detail. */
export function RunHistory({ runs }: { runs: readonly CiReportRun[] }) {
  const [limit, setLimit] = useState(PAGE);
  return (
    <Card testID="CiRunHistory">
      <CardTitle>Runs</CardTitle>
      <CardContent gap="xs">
        {runs.slice(0, limit).map((run) => {
          const id = run.run.run_id;
          const status = runStatus(run);
          return (
            <ListItem
              key={id}
              variant="grouped"
              showChevron
              accessibilityLabel={`${run.run.workflow ?? 'run'} ${id}, ${status}`}
              onPress={() => {
                Logger.info('dashboards.ci.run_opened', { runId: id });
                router.push(`/dashboards/ci/run/${id}`);
              }}
              testID={`CiRun-${id}`}
            >
              <Row gap="sm" align="center">
                <StatusDot status={status} testID={`CiRun-${id}-Status`} />
                <Stack fill gap="none">
                  <Text variant="small" numberOfLines={1}>{run.run.workflow ?? 'run'}</Text>
                  <Text variant="muted">{`${formatStamp(run.ts)} · ${id}`}</Text>
                </Stack>
                <Text variant="strong" testID={`CiRun-${id}-Wall`}>{run.run.wall_s === null ? '-' : formatDuration(run.run.wall_s)}</Text>
              </Row>
            </ListItem>
          );
        })}
        {runs.length > limit ? <Button label={`Show ${Math.min(PAGE, runs.length - limit)} more`} emphasis="plain" onPress={() => setLimit(limit + PAGE)} testID="CiRunHistory-More" /> : null}
      </CardContent>
    </Card>
  );
}
