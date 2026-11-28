import type { OrchestrationProposedPlan } from '@app/remote-chat-agent-contracts/orchestration';
import { useSkin } from '@lib/skin';

import type { ThreadFeedEntry } from '../../domain';

export type ProposedPlanCardProps = {
  entry: Extract<ThreadFeedEntry, { kind: 'proposed-plan' }>;
  onImplement?: (plan: OrchestrationProposedPlan) => void;
};

export function ProposedPlanCard({ entry, onImplement }: ProposedPlanCardProps): React.ReactElement {
  const { Button, Card, Markdown, Text } = useSkin();
  return (
    <Card tone="accent" testID={`PlanCard-${entry.id}`} gap="sm">
      <Text variant="strong">Proposed plan</Text>
      <Markdown content={entry.plan.planMarkdown} />
      <Button label="Implement" icon="rocket" onPress={() => onImplement?.(entry.plan)} testID={`PlanCardImplement-${entry.id}`} />
    </Card>
  );
}
