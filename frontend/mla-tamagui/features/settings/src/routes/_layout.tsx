import { SkinThemeBoundary } from '@lib/skin';
import { Stack } from 'expo-router';

export const unstable_settings = { anchor: 'index' };

export default function SettingsLayout() {
  return (
    <SkinThemeBoundary>
      <Stack screenOptions={{ headerShown: false }} />
    </SkinThemeBoundary>
  );
}
