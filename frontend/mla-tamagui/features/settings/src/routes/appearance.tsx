import { profiledRoute } from '@lib/app-platform';
import { AppearanceSettingsScreen } from '../ui/AppearanceSettingsScreen';

function AppearanceSettingsRoute() {
  return <AppearanceSettingsScreen />;
}

export default profiledRoute('settings/appearance', AppearanceSettingsRoute);
