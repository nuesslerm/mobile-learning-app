import type { CiRunPage } from '@db/ci-store';
import { Row, Stack, Text } from '@lib/skin/layout';
import { Badge } from '@lib/skin/ui';

import { costLines } from '../../../domain/ci/costs';
import { STATUS_WORDS, statusOf } from '../../../domain/ci/runAnswers';
import { formatDuration } from '../../../domain/figures';
import { formatStamp } from '../../../domain/timeWindow';
import { useCacheCosts } from '../../../state/ciQueries';
import { Tile } from '../../shared/Tile';

const TONES = { success: 'success', failure: 'danger', cancelled: 'muted' } as const;

function against(page: CiRunPage): string {
  const before = page.previous;
  if (!before) return 'The first run with a page.';
  const change = Math.round(page.run.wallS - before.wallS);
  if (change === 0) return 'As long as the run before.';
  return `${formatDuration(Math.abs(change))} ${change < 0 ? 'shorter' : 'longer'} than the run before.`;
}

/** A gate fails over cancelled jobs too, so they are counted beside the failed ones. */
function failedWords({ run, jobs }: CiRunPage): string {
  const cancelled = jobs.filter((job) => job.conclusion === 'cancelled').length;
  return `Failed: ${run.failedJobs.join(', ')}${cancelled > 0 ? ` · ${cancelled} cancelled` : ''}`;
}

function CostTile() {
  const costs = useCacheCosts();
  if (costs?.status !== 'ready') return null;
  const text = costLines(costs.data).map(({ provider, amount }) => `${provider} ${amount}`).join(' · ');
  return <Tile label="Caches cost this month" value={text} testID="RunHeadline-cost" minWidth={260} grow={3} strong />;
}

/** The run's result, how long it took and its size. */
export function RunHeadline({ page }: { page: CiRunPage }) {
  const { run } = page;
  const status = statusOf(run);
  return (
    <Stack gap="sm" testID="RunHeadline">
      <Row gap="sm" align="center" wrap>
        <Badge label={STATUS_WORDS[status]} tone={TONES[status]} testID="RunHeadline-Status" />
        <Text variant="title" testID="RunHeadline-Wall">{formatDuration(run.wallS)}</Text>
        <Text variant="muted" testID="RunHeadline-Change">{against(page)}</Text>
      </Row>
      <Stack gap="none">
        <Text variant="strong" numberOfLines={2} testID="RunHeadline-Title">{run.title || run.sha.slice(0, 9)}</Text>
        <Text variant="muted">{`${run.sha.slice(0, 9)} · ${formatStamp(run.startedAt)} UTC · run ${run.runId}`}</Text>
      </Stack>
      {run.failedJobs.length > 0 ? <Text tone="danger" testID="RunHeadline-Failed">{failedWords(page)}</Text> : null}
      <Row gap="sm" wrap>
        <Tile label="Jobs" value={String(run.jobs)} testID="RunHeadline-jobs" strong />
        <Tile label="Machine time" value={formatDuration(run.runnerS)} testID="RunHeadline-runner" strong />
        <CostTile />
      </Row>
    </Stack>
  );
}
