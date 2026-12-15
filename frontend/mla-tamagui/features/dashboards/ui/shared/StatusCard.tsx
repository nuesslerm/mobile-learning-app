import { Stack } from '@lib/skin/layout';
import { Card, CardContent, CardHeader, Spinner, Text } from '@lib/skin/ui';
import type { ReactNode } from 'react';

import type { ReportingResult } from '../../domain/ports';

export function CardTitle({ children }: { children: ReactNode }) {
  return <CardHeader><Text variant="large">{children}</Text></CardHeader>;
}

/** A card that says what is missing and which record would fill it. */
export function EmptyCard({ title, reason, testID }: { title: string; reason: string; testID: string }) {
  return (
    <Card testID={testID}>
      <CardTitle>{title}</CardTitle>
      <CardContent><Text variant="muted" testID={`${testID}-Reason`}>{reason}</Text></CardContent>
    </Card>
  );
}

/** What a report that has not arrived looks like; renders the body only for a ready, non-empty report. */
export function ReportState<T>({ result, label, testID, children }: { result: ReportingResult<T> | undefined; label: string; testID: string; children: (data: T) => ReactNode }) {
  if (!result) return <Stack align="center" paddingY={32} testID={`${testID}-Loading`}><Spinner /></Stack>;
  if (result.status === 'not-configured') {
    return <Text variant="muted" marginX="lg" testID={`${testID}-NotConfigured`}>{`No ${label} report URL is configured, so there is nothing to show.`}</Text>;
  }
  if (result.status === 'unreachable') {
    return <Text variant="muted" marginX="lg" testID={`${testID}-Unreachable`}>{`The ${label} report is unreachable: ${result.reason}.`}</Text>;
  }
  return <>{children(result.data)}</>;
}
