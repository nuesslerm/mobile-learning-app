import type { OrchestrationProposedPlan } from '@app/remote-chat-agent-contracts/orchestration';
import { Text } from '@lib/skin/layout';
import { Button, Card, Markdown } from '@lib/skin/ui';

import type { ThreadFeedEntry } from '../../domain';

export type ProposedPlanCardProps = {
  entry: Extract<ThreadFeedEntry, { kind: 'proposed-plan' }>;
  onImplement?: (plan: OrchestrationProposedPlan) => void;
};

export function ProposedPlanCard({ entry, onImplement }: ProposedPlanCardProps): React.ReactElement {
  return (
    <Card tone="accent" testID={`PlanCard-${entry.id}`} gap="sm">
      <Text variant="strong">Proposed plan</Text>
      <Markdown content={entry.plan.planMarkdown} />
      <Button label="Implement" icon="rocket" onPress={() => onImplement?.(entry.plan)} testID={`PlanCardImplement-${entry.id}`} />
    </Card>
  );
}
