import { createFlowApp, screen } from '@lib/flow-test-harness';
import { describe, expect, it } from 'vitest';

import type { DashboardsPorts } from '../../domain/ports';
import { usePlans } from '../../state/reportingQueries';
import { DASHBOARDS_OVERRIDES, DashboardsContainer } from '../DashboardsContainer';

function Probe() {
  const plans = usePlans();
  return <>{plans?.status === 'unreachable' ? plans.reason : ''}</>;
}

const app = createFlowApp({
  routes: { '../routes/index.tsx': { default: () => <DashboardsContainer><Probe /></DashboardsContainer> } },
  routesRoot: '../routes/',
  basePath: '/dashboards',
});

describe('the dashboards container', () => {
  it('given an overriding reporting gateway, when a screen under the container asks for the plans, then the override answers', async () => {
    const reportingGateway = { getPlans: async () => ({ status: 'unreachable', reason: 'from-the-test' }) } as unknown as DashboardsPorts['reportingGateway'];

    await app.render('/dashboards', { overrides: { [DASHBOARDS_OVERRIDES.name]: { reportingGateway } } });

    expect(await screen.findByText('from-the-test')).toBeTruthy();
  });
});
