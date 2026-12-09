import { Row } from '@lib/skin/layout';
import { Chip, Text } from '@lib/skin/ui';
import type { CiReportRun } from '@db/ci-store';

export const PICKABLE_RUNS = 6;

/** The newest runs of the period as chips; the label is the run's last digits. */
export function RunPicker({ title, runs, value, onPick, testID }: { title: string; runs: CiReportRun[]; value: string; onPick: (runId: string) => void; testID: string }) {
  return (
    <Row gap="xs" wrap align="center" testID={testID}>
      <Text variant="muted" caps>{title}</Text>
      {runs.slice(0, PICKABLE_RUNS).map((run) => (
        <Chip key={run.run.run_id} label={run.run.run_id.slice(-5)} size="sm" selected={run.run.run_id === value} onPress={() => onPick(run.run.run_id)} testID={`${testID}-Chip-${run.run.run_id}`} />
      ))}
    </Row>
  );
}
