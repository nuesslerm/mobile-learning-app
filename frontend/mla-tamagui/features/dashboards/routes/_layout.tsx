import { profiledRoute } from '@lib/app-platform';
import { Stack } from 'expo-router';

import { DashboardsContainer } from '../di/DashboardsContainer';

function DashboardsLayout() {
  return (
    <DashboardsContainer>
      <Stack screenOptions={{ headerShown: false }} />
    </DashboardsContainer>
  );
}

export default profiledRoute('dashboards/_layout', DashboardsLayout);
