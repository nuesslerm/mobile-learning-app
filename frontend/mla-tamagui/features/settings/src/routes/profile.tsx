import { profiledRoute } from '@lib/app-platform';
import { ProfileSettingsScreen } from '../ui/ProfileSettingsScreen';

function ProfileSettingsRoute() {
  return <ProfileSettingsScreen />;
}

export default profiledRoute('settings/profile', ProfileSettingsRoute);
