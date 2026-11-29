import { screen, flowSkin } from '@lib/flow-test-harness';
import { describe, expect, it } from 'vitest';

import { app } from './app';

describe(`Dashboards and the service report under the ${flowSkin} skin`, () => {
  it.each([
    ['/dashboards', 'DashboardsRow-Infrastructure'],
    ['/dashboards/infra', 'InfraWindowSelectorControl'],
    ['/dashboards/agents', 'AgentsMeasureSelectorControl'],
    ['/service-report', 'ServiceReportScreen-RefreshButton'],
  ])('Given a build made for the skin, When %s opens, Then the skin draws its controls', async (route, control) => {
    await app.render(route);

    expect(await screen.findByTestId(control)).toBeTruthy();
  });
});
