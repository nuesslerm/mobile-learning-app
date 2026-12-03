import { Stack } from 'expo-router';
import type { ReactNode } from 'react';

export function OrcaNavigatorHeader({ render }: { render: () => ReactNode }) {
  return <Stack.Screen options={{ headerShown: true, header: render }} />;
}
