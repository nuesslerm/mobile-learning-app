import { profiledRoute } from '@lib/app-platform';
import { PerfDashboardScreen } from '../ui/PerfDashboardScreen';

function PerfDashboardRoute() {
  return <PerfDashboardScreen />;
}

export default profiledRoute('dashboards/perf', PerfDashboardRoute);
