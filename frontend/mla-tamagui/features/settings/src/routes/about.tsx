import { profiledRoute } from '@lib/app-platform';
import { AboutSettingsScreen } from '../ui/AboutSettingsScreen';

function AboutSettingsRoute() {
  return <AboutSettingsScreen />;
}

export default profiledRoute('settings/about', AboutSettingsRoute);
