import { profiledRoute } from '@lib/app-platform';
import { DashboardsIndexScreen } from '../ui/DashboardsIndexScreen';

function DashboardsIndexRoute() {
  return <DashboardsIndexScreen />;
}

export default profiledRoute('dashboards/index', DashboardsIndexRoute);
