import { Row, Stack } from '@lib/skin/layout';
import { Text } from '@lib/skin/ui';

import { formatNumber, type Figure } from '../../domain/period';

import { DeltaChip } from './DeltaChip';

/** A summary row of 3 to 4 numbers, each with its change against the prior period. */
export function FigureRow({ figures, testID, digits = 1 }: { figures: Figure[]; testID: string; digits?: number }) {
  return (
    <Row gap="sm" wrap testID={testID}>
      {figures.map((figure) => (
        <Stack key={figure.id} gap="xs" padding="md" radius="md" surface="group" fill testID={`${testID}-${figure.id}`}>
          <Text variant="muted" caps>{figure.label}</Text>
          <Text variant="title" testID={`${testID}-${figure.id}-Value`}>
            {figure.value === null ? '-' : `${formatNumber(figure.value, figure.unit === '' ? 0 : digits)}${figure.unit}`}
          </Text>
          <DeltaChip figure={figure} testID={`${testID}-${figure.id}-Delta`} />
        </Stack>
      ))}
    </Row>
  );
}
