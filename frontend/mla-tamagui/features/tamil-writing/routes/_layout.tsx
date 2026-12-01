import { SkinThemeBoundary } from '@lib/skin';
import { Stack } from 'expo-router';

import { TamilWritingContainer } from '../di/TamilWritingContainer';

export default function TamilWritingLayout() {
  return (
    <TamilWritingContainer>
      <SkinThemeBoundary>
        <Stack screenOptions={{ headerShown: false }} />
      </SkinThemeBoundary>
    </TamilWritingContainer>
  );
}
