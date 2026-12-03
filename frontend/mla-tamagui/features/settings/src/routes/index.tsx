import { profiledRoute } from '@lib/app-platform';
import { SettingsIndexScreen } from '../ui/SettingsIndexScreen';

function SettingsIndexRoute() {
  return <SettingsIndexScreen />;
}

export default profiledRoute('settings/index', SettingsIndexRoute);
