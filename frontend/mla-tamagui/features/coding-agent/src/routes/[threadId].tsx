import { profiledRoute } from '@lib/app-platform';
import { useLocalSearchParams } from 'expo-router';
import { T3MobileScreen } from '../ui/T3MobileScreen';

function CodingAgentThreadRoute() {
  const { threadId } = useLocalSearchParams<{ threadId: string }>();
  return <T3MobileScreen threadId={threadId} />;
}

export default profiledRoute('coding-agent/[threadId]', CodingAgentThreadRoute);
