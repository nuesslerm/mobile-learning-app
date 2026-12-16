import { Logger } from '@lib/logging';
import { Row, Stack, Text } from '@lib/skin/layout';
import { Badge, Icon, ListItem } from '@lib/skin/ui';
import { useState } from 'react';

import { slowestJob, type Waterfall, type WaterfallStep } from '../../domain/ci/ciView';
import { formatDuration } from '../../domain/figures';
import { dotStatusOf, StatusDot } from '../shared/StatusDot';

import { StepPanel } from './StepPanel';

/** On a phone: each job a section that opens to its steps, the slowest one open; a picked step shows its detail under it. */
export function JobSections({ waterfall, commandsKept, selected, onSelect, testsLabelOf, onOpenTests, openedJob = null }: {
  waterfall: Waterfall;
  commandsKept: boolean;
  selected: string | null;
  onSelect: (key: string | null) => void;
  testsLabelOf?: (step: WaterfallStep) => string | null;
  onOpenTests?: (step: WaterfallStep) => void;
  openedJob?: string | null;
}) {
  const [open, setOpen] = useState<ReadonlySet<string>>(() => new Set([openedJob ?? slowestJob(waterfall) ?? '']));
  const toggle = (job: string) => {
    const next = new Set(open);
    if (next.has(job)) next.delete(job);
    else next.add(job);
    Logger.info('dashboards.ci.job_toggled', { job, open: next.has(job) });
    setOpen(next);
  };
  return (
    <Stack gap="sm" testID="CiJobSections">
      {waterfall.jobs.map((job) => {
        const isOpen = open.has(job.job);
        return (
          <Stack key={job.job} gap="none" radius="md" surface="group" testID={`CiJob-${job.job}`}>
            <ListItem variant="grouped" accessibilityLabel={`${job.job}, ${formatDuration(job.durationS)}, ${isOpen ? 'open' : 'closed'}`} onPress={() => toggle(job.job)} testID={`CiJob-${job.job}-Header`}>
              <Row gap="sm" align="center">
                <StatusDot status={dotStatusOf(job.conclusion)} />
                <Stack fill gap="none">
                  <Text variant="strong" numberOfLines={1}>{job.job}</Text>
                  <Text variant="muted">{`${job.steps.length} steps`}</Text>
                </Stack>
                {job.critical ? <Badge label="critical path" tone="outline" testID={`CiJob-${job.job}-Critical`} /> : null}
                <Text variant="strong" testID={`CiJob-${job.job}-Duration`}>{formatDuration(job.durationS)}</Text>
                <Icon name={isOpen ? 'chevron-up' : 'chevron-down'} size={16} tone="muted" />
              </Row>
            </ListItem>
            {isOpen ? (
              <Stack gap="none" paddingBottom="xs" testID={`CiJob-${job.job}-Steps`}>
                {job.steps.map((step) => (
                  <Stack key={step.key} gap="none">
                    <ListItem
                      variant="grouped"
                      selected={step.key === selected}
                      accessibilityLabel={`${step.name}, ${formatDuration(step.durationS)}`}
                      onPress={() => { Logger.info('dashboards.ci.step_picked', { job: step.job, stepNo: step.stepNo }); onSelect(step.key === selected ? null : step.key); }}
                      testID={`CiStep-${step.key}`}
                    >
                      <Row gap="sm" align="center">
                        <StatusDot status={dotStatusOf(step.conclusion)} size={6} />
                        <Text variant="small" grow numberOfLines={1}>{step.name}</Text>
                        <Text variant="small" testID={`CiStep-${step.key}-Duration`}>{formatDuration(step.durationS)}</Text>
                      </Row>
                    </ListItem>
                    {step.key === selected ? <Stack paddingX="sm" paddingBottom="sm"><StepPanel step={step} commandsKept={commandsKept} testsLabel={testsLabelOf?.(step) ?? null} onOpenTests={onOpenTests ? () => onOpenTests(step) : undefined} testID="CiStepPanel" /></Stack> : null}
                  </Stack>
                ))}
              </Stack>
            ) : null}
          </Stack>
        );
      })}
    </Stack>
  );
}
