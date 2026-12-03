import { profiledRoute } from '@lib/app-platform';
import { Stack } from 'expo-router';

import { CodingAgentContainer } from '../di/CodingAgentContainer';

function CodingAgentLayout() {
  return (
    <CodingAgentContainer>
      <Stack screenOptions={{ headerShown: false }} />
    </CodingAgentContainer>
  );
}

export default profiledRoute('coding-agent/_layout', CodingAgentLayout);
