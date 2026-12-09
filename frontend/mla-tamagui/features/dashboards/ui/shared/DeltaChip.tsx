import { Badge } from '@lib/skin/ui';

import { formatDelta, type Figure } from '../../domain/figures';

/** The change against the prior period. Never a verdict colour: inside the run-to-run spread it is muted, outside it is accented. */
export function DeltaChip({ figure, testID }: { figure: Figure; testID: string }) {
  if (figure.state === 'none' || figure.deltaPct === null) {
    return <Badge label="no prior period" tone="muted" testID={testID} />;
  }
  const spread = figure.spreadPct === null ? '' : ` · spread ±${figure.spreadPct.toFixed(0)}%`;
  if (figure.state === 'inside-spread') {
    return <Badge label={`${formatDelta(figure.deltaPct)}${spread}`} tone="muted" testID={testID} />;
  }
  return <Badge label={`${formatDelta(figure.deltaPct)}${spread}`} tone="accent" testID={testID} />;
}
