import { SkinThemeBoundary } from '@lib/skin';
import { Stack } from 'expo-router';

import { ServiceReportContainer } from '../di/ServiceReportContainer';

export default function ServiceReportLayout() {
  return (
    <ServiceReportContainer>
      <SkinThemeBoundary>
        <Stack screenOptions={{ headerShown: false }} />
      </SkinThemeBoundary>
    </ServiceReportContainer>
  );
}
