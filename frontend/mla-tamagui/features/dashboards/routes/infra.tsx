import { profiledRoute } from '@lib/app-platform';
import { InfraDashboardScreen } from '../ui/InfraDashboardScreen';

function InfraDashboardRoute() {
  return <InfraDashboardScreen />;
}

export default profiledRoute('dashboards/infra', InfraDashboardRoute);
