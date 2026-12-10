import { profiledRoute } from '@lib/app-platform';
import { useLocalSearchParams } from 'expo-router';

import { DashboardsTabsScreen, testFilterOf } from '../ui/DashboardsTabsScreen';

function TestsDashboardRoute() {
  const { kind, run, job } = useLocalSearchParams<{ kind?: string; run?: string; job?: string }>();
  return <DashboardsTabsScreen key={`${kind ?? ''}|${run ?? ''}|${job ?? ''}`} initialTab="tests" initialFilter={testFilterOf({ kind, run, job })} />;
}

export default profiledRoute('dashboards/tests', TestsDashboardRoute);
