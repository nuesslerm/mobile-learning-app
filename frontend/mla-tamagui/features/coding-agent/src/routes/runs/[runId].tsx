import { profiledRoute } from '@lib/app-platform';
import { useLocalSearchParams } from 'expo-router';

import { DispatchRunScreen } from '../../ui/DispatchRunScreen';

function CodingAgentRunRoute() {
  const params = useLocalSearchParams<{ runId: string }>();

  return <DispatchRunScreen runId={params.runId} />;
}

export default profiledRoute('coding-agent/runs/[runId]', CodingAgentRunRoute);
