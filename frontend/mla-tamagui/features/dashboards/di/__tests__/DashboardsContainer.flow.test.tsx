import { createFlowApp, screen } from '@lib/flow-test-harness';
import { describe, expect, it } from 'vitest';

import type { DashboardsPorts } from '../../domain/ports';
import { useDashboardsPorts } from '../../state/ports';
import { DASHBOARDS_OVERRIDES, DashboardsContainer } from '../DashboardsContainer';

function Probe() {
  const { reportingGateway } = useDashboardsPorts();
  return <>{(reportingGateway as unknown as { name: string }).name}</>;
}

const app = createFlowApp({
  routes: { '../routes/index.tsx': { default: () => <DashboardsContainer><Probe /></DashboardsContainer> } },
  routesRoot: '../routes/',
  basePath: '/dashboards',
});

describe('the dashboards container', () => {
  it('given an overriding reporting gateway, when a screen under the container reads its ports, then it is handed the override', async () => {
    const reportingGateway = { name: 'from-the-test' } as unknown as DashboardsPorts['reportingGateway'];

    await app.render('/dashboards', { overrides: { [DASHBOARDS_OVERRIDES.name]: { reportingGateway } } });

    expect(screen.getByText('from-the-test')).toBeTruthy();
  });
});
