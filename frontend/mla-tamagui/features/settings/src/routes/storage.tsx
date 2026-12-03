import { profiledRoute } from '@lib/app-platform';
import { StorageSettingsScreen } from '../ui/StorageSettingsScreen';

function StorageSettingsRoute() {
  return <StorageSettingsScreen />;
}

export default profiledRoute('settings/storage', StorageSettingsRoute);
