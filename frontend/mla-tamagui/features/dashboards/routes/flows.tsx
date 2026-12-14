import { profiledRoute } from '@lib/app-platform';
import { useLocalSearchParams } from 'expo-router';

import { flowLayoutOf } from '../domain/flowLayouts';
import { DashboardsTabsScreen } from '../ui/DashboardsTabsScreen';

function FlowsDashboardRoute() {
  const { variant } = useLocalSearchParams<{ variant?: string }>();
  const layout = flowLayoutOf(variant);
  return <DashboardsTabsScreen key={layout ?? 'compare'} initialTab="flows" flowLayout={layout} />;
}

export default profiledRoute('dashboards/flows', FlowsDashboardRoute);
