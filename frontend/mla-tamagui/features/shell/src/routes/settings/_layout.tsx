import { profiledRoute } from '@lib/app-platform';
import { SkinThemeBoundary } from '@lib/skin';
import { Stack } from 'expo-router';

export const unstable_settings = { anchor: 'index' };

function SettingsLayout() {
  return (
    <SkinThemeBoundary>
      <Stack screenOptions={{ headerShown: false }} />
    </SkinThemeBoundary>
  );
}

export default profiledRoute('shell/settings/_layout', SettingsLayout);
