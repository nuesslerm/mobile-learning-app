import { Row, Stack } from '@lib/skin/layout';
import { Card, CardContent, ProgressBar, Text } from '@lib/skin/ui';
import type { CiReportRun } from '@db/ci-store';

import { runLabel, stepTiming } from '../../domain/ci/ciView';
import { formatDuration } from '../../domain/period';
import { CardTitle } from '../shared/StatusCard';

export function StepTimingCard({ run }: { run: CiReportRun }) {
  const timing = stepTiming(run);
  const hidden = timing.hiddenSkipped + timing.hiddenPlaceholders;
  return (
    <Card testID="CiStepsCard">
      <CardTitle>Step timing</CardTitle>
      <CardContent gap="sm">
        <Text variant="muted" testID="CiStepsCard-Run">{`${runLabel(run)}, slowest steps first`}</Text>
        {timing.bars.length === 0 ? (
          <Text variant="muted" testID="CiStepsCard-Empty">This run has no timed steps.</Text>
        ) : (
          timing.bars.map((bar, i) => (
            <Stack key={`${bar.job}-${bar.step}-${i}`} gap="xs" testID={`CiStep-${i}`}>
              <Row gap="sm" align="center">
                <Text variant="small" grow numberOfLines={1}>{bar.step}</Text>
                <Text variant="strong" testID={`CiStep-${i}-Duration`}>{formatDuration(bar.secs)}</Text>
              </Row>
              <ProgressBar ratio={bar.ratio} testID={`CiStep-${i}-Bar`} />
              <Text variant="muted" numberOfLines={1}>{bar.job}</Text>
            </Stack>
          ))
        )}
        {hidden === 0 ? null : (
          <Text variant="muted" testID="CiStepsCard-Hidden">
            {`${hidden} jobs hidden: ${timing.hiddenSkipped} skipped, ${timing.hiddenPlaceholders} sampler placeholders without a start time.`}
          </Text>
        )}
      </CardContent>
    </Card>
  );
}
