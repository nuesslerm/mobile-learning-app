import { profiledRoute } from '@lib/app-platform';
import { AgentsDashboardScreen } from '../ui/AgentsDashboardScreen';

function AgentsDashboardRoute() {
  return <AgentsDashboardScreen />;
}

export default profiledRoute('dashboards/agents', AgentsDashboardRoute);
