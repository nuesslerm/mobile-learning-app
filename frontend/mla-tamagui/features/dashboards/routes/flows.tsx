import { profiledRoute } from '@lib/app-platform';

import { DashboardsTabsScreen } from '../ui/DashboardsTabsScreen';

function FlowsDashboardRoute() {
  return <DashboardsTabsScreen initialTab="flows" />;
}

export default profiledRoute('dashboards/flows', FlowsDashboardRoute);
