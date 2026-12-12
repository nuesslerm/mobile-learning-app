import { profiledRoute } from '@lib/app-platform';
import { DashboardsTabsScreen } from '../ui/DashboardsTabsScreen';

function PerfDashboardRoute() {
  return <DashboardsTabsScreen initialTab="perf" />;
}

export default profiledRoute('dashboards/perf', PerfDashboardRoute);
