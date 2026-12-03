import { profiledRoute } from '@lib/app-platform';
import { NotificationSettingsScreen } from '../ui/NotificationSettingsScreen';

function NotificationSettingsRoute() {
  return <NotificationSettingsScreen />;
}

export default profiledRoute('settings/notifications', NotificationSettingsRoute);
