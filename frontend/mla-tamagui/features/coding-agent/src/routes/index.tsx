import { profiledRoute } from '@lib/app-platform';
import { Stack, useLocalSearchParams } from 'expo-router';
import { T3MobileScreen } from '../ui/T3MobileScreen';

function CodingAgentHome() {
  const { workspace } = useLocalSearchParams<{ workspace?: string }>();
  return (
    <>
      <Stack.Screen
        options={{
          gestureEnabled: workspace !== '1',
          orientation: workspace === '1' ? 'all' : 'portrait',
        }}
      />
      <T3MobileScreen />
    </>
  );
}

export default profiledRoute('coding-agent/index', CodingAgentHome);
