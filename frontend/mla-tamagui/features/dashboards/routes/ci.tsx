import { profiledRoute } from '@lib/app-platform';
import { DashboardsTabsScreen } from '../ui/DashboardsTabsScreen';

function CiDashboardRoute() {
  return <DashboardsTabsScreen initialTab="ci" />;
}

export default profiledRoute('dashboards/ci', CiDashboardRoute);
