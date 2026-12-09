import { Stack } from '@lib/skin/layout';
import { Text } from '@lib/skin/ui';
import { useState } from 'react';

import { cacheBars, ciFigures, runsIn } from '../../domain/ci/ciView';
import type { Period } from '../../domain/period';
import { useCiReport } from '../../state/ciQueries';
import { FigureRow } from '../shared/FigureRow';
import { ReportState } from '../shared/StatusCard';

import { CacheCard } from './CacheCard';
import { CompareCard } from './CompareCard';
import { RunPicker } from './RunPicker';
import { StepTimingCard } from './StepTimingCard';

export function CiTab({ period }: { period: Period }) {
  const result = useCiReport();
  const [stepsPick, setSteps] = useState<string | null>(null);
  const [fromPick, setFrom] = useState<string | null>(null);
  const [toPick, setTo] = useState<string | null>(null);
  return (
    <ReportState result={result} label="CI" testID="CiTab">
      {(doc) => {
        const runs = runsIn(doc, period);
        if (runs.length === 0) {
          return <Text variant="muted" marginX="lg" testID="CiTab-Empty">No CI run in this period.</Text>;
        }
        const find = (id: string | null) => runs.find((r) => r.run.run_id === id);
        const steps = find(stepsPick) ?? runs.find((r) => r.jobs.some((j) => j.steps.length > 0)) ?? runs[0]!;
        const to = find(toPick) ?? runs[0]!;
        const from = find(fromPick) ?? runs[1] ?? runs[0]!;
        return (
          <Stack gap="md" paddingX="lg" paddingBottom="lg" testID="CiTab-Content">
            <FigureRow figures={ciFigures(doc, period)} testID="CiFigures" digits={0} />
            <RunPicker title="Run" runs={runs} value={steps.run.run_id} onPick={setSteps} testID="CiStepsPicker" />
            <StepTimingCard run={steps} />
            <CacheCard bars={cacheBars(doc)} />
            <RunPicker title="From" runs={runs} value={from.run.run_id} onPick={setFrom} testID="CiFromPicker" />
            <RunPicker title="To" runs={runs} value={to.run.run_id} onPick={setTo} testID="CiToPicker" />
            <CompareCard a={from} b={to} />
          </Stack>
        );
      }}
    </ReportState>
  );
}
