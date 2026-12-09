import { Row, Stack } from '@lib/skin/layout';
import { Card, CardContent, Text } from '@lib/skin/ui';
import type { CiReportRun } from '@db/ci-store';

import { compareRuns, runLabel, type CompareRow } from '../../domain/ci/ciView';
import { formatDelta, formatDuration } from '../../domain/period';
import { CardTitle } from '../shared/StatusCard';

function cell(value: number | null, unit: CompareRow['unit']): string {
  if (value === null) return '-';
  if (unit === 's') return formatDuration(value);
  return unit === '%' ? `${value.toFixed(0)}%` : String(value);
}

export function CompareCard({ a, b }: { a: CiReportRun; b: CiReportRun }) {
  return (
    <Card testID="CiCompareCard">
      <CardTitle>Compare two runs</CardTitle>
      <CardContent gap="xs">
        <Text variant="muted" testID="CiCompareCard-Runs">{`${runLabel(a)} against ${runLabel(b)}`}</Text>
        <Row gap="sm">
          <Text variant="muted" caps grow>Measure</Text>
          <Text variant="muted" caps>From</Text>
          <Text variant="muted" caps>To</Text>
          <Text variant="muted" caps>Change</Text>
        </Row>
        {compareRuns(a, b).map((row) => (
          <Row key={row.label} gap="sm" align="center" testID={`CiCompare-${row.label}`}>
            <Stack fill><Text variant="small">{row.label}</Text></Stack>
            <Text variant="small" testID={`CiCompare-${row.label}-From`}>{cell(row.a, row.unit)}</Text>
            <Text variant="small" testID={`CiCompare-${row.label}-To`}>{cell(row.b, row.unit)}</Text>
            <Text variant="strong" testID={`CiCompare-${row.label}-Change`}>{row.changePct === null ? '-' : formatDelta(row.changePct)}</Text>
          </Row>
        ))}
      </CardContent>
    </Card>
  );
}
