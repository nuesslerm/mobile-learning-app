import { Text } from '@lib/skin/layout';
import { Badge } from '@lib/skin/ui';

import { formatDelta, type Figure } from '../../domain/figures';

export function deltaLabel(figure: Figure): string {
  if (figure.state === 'none' || figure.deltaPct === null) return 'no prior period';
  const spread = figure.spreadPct === null ? '' : ` · spread ±${figure.spreadPct.toFixed(0)}%`;
  return `${formatDelta(figure.deltaPct)}${spread}`;
}

/** The change against the prior period. Never a verdict colour: inside the run-to-run spread it is muted text, outside it an accent badge. */
export function DeltaChip({ figure, testID }: { figure: Figure; testID: string }) {
  if (figure.state === 'moved') return <Badge label={deltaLabel(figure)} tone="accent" testID={testID} />;
  return <Text variant="muted" numberOfLines={1} testID={testID}>{deltaLabel(figure)}</Text>;
}
