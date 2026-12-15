import { Row, Stack } from '@lib/skin/layout';
import { Card, CardContent, ProgressBar, Text } from '@lib/skin/ui';

import type { CacheBar } from '../../domain/ci/ciView';
import { CardTitle } from '../shared/StatusCard';

export function CacheCard({ bars }: { bars: CacheBar[] }) {
  return (
    <Card testID="CiCacheCard">
      <CardTitle>Cache hit rate by job</CardTitle>
      <CardContent gap="sm">
        {bars.length === 0 ? (
          <Text variant="muted" testID="CiCacheCard-Empty">No Nx task has been recorded for a job yet.</Text>
        ) : (
          bars.map((bar) => (
            <Stack key={bar.job} gap="xs" testID={`CiCache-${bar.job}`}>
              <Row gap="sm" align="center">
                <Text variant="small" grow numberOfLines={1}>{bar.job}</Text>
                <Text variant="strong" testID={`CiCache-${bar.job}-Rate`}>{`${bar.hitRatePct.toFixed(0)}%`}</Text>
              </Row>
              <ProgressBar ratio={bar.hitRatePct / 100} testID={`CiCache-${bar.job}-Bar`} />
              <Text variant="muted">{`${bar.tasks} tasks in the last runs`}</Text>
            </Stack>
          ))
        )}
        <Text variant="muted">Why a task missed is not shown: nearly every miss reads never-stored.</Text>
      </CardContent>
    </Card>
  );
}
