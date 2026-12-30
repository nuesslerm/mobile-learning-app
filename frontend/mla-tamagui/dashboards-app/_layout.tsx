import '../lib/logger';
import '../lib/tracing';
import '@lib/app-platform/crashHandlerBoot';

import { SkinRoot } from '@feature/shell/SkinRoot';
import { FailureNotice, ReportingBoundary } from '@lib/app-platform';
import { SkinThemeBoundary } from '@lib/skin';
import { RootProvider } from '@lib/skin/ui';
import { Stack } from 'expo-router';
import { SafeAreaProvider } from 'react-native-safe-area-context';

import { SignInContainer } from '@/features/dashboards/di/SignInContainer';
import { SignInGate } from '@/features/dashboards/ui/signIn/SignInGate';

export default function DashboardsSiteLayout() {
  return (
    <ReportingBoundary name="root" fallback={(recover) => <FailureNotice onRetry={recover} />}>
      <SafeAreaProvider>
        <RootProvider>
          <SkinRoot>
            <SkinThemeBoundary>
              <SignInContainer>
                <SignInGate>
                  <Stack screenOptions={{ headerShown: false, animation: 'none' }} />
                </SignInGate>
              </SignInContainer>
            </SkinThemeBoundary>
          </SkinRoot>
        </RootProvider>
      </SafeAreaProvider>
    </ReportingBoundary>
  );
}
