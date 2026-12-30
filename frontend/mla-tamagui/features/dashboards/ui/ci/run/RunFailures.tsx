import type { CiRunPage } from '@db/ci-store';
import { Stack, Text } from '@lib/skin/layout';
import { Card, CardContent, Text as SelectableText } from '@lib/skin/ui';

import { failuresOf } from '../../../domain/ci/runAnswers';
import { CardTitle } from '../../shared/StatusCard';

/** What the log of each failed job said; nothing for a run without one. */
export function RunFailures({ page }: { page: CiRunPage }) {
  const failures = failuresOf(page);
  if (failures.length === 0) return null;
  return (
    <Card testID="RunFailures">
      <CardTitle>Why did it fail?</CardTitle>
      <CardContent gap="md">
        {failures.map(({ job, step, lines }) => (
          <Stack key={job} gap="xs" testID={`RunFailure-${job}`}>
            <Text variant="strong">{step === '' ? job : `${job} · ${step}`}</Text>
            {lines.length === 0 ? <Text variant="muted">Its log could not be read.</Text> : null}
            {lines.map((line, i) => <SelectableText key={i} variant="code" selectable>{line}</SelectableText>)}
          </Stack>
        ))}
      </CardContent>
    </Card>
  );
}
