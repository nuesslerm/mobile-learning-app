import { profiledRoute } from '@lib/app-platform';

import { DashboardsTabsScreen } from '../ui/DashboardsTabsScreen';

function TracesDashboardRoute() {
  return <DashboardsTabsScreen initialTab="traces" />;
}

export default profiledRoute('dashboards/traces', TracesDashboardRoute);
