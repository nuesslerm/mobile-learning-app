import { Row, Stack } from '@lib/skin/layout';
import { StatTile } from '@lib/skin/ui';

import type { Summary } from '../../domain/perf/perfReportSchema';

export function PerfSummaryTiles({ summary }: { summary: Summary }) {
  return (
    <Row gap="sm" testID="PerfSummaryTiles">
      <Stack fill testID="PerfTile-regressed">
        <StatTile icon="circle-x" value={String(summary.regressed)} label="Regressed" />
      </Stack>
      <Stack fill testID="PerfTile-improved">
        <StatTile icon="circle-check" value={String(summary.improved)} label="Improved" />
      </Stack>
      <Stack fill testID="PerfTile-same">
        <StatTile icon="circle-minus" value={String(summary.same)} label="Same" />
      </Stack>
    </Row>
  );
}
