import { screen, flowSkin } from '@lib/flow-test-harness';
import { describe, expect, it } from 'vitest';

import { app } from '../../app';

describe(`Dashboards under the ${flowSkin} skin`, () => {
  it.each([
    ['/dashboards', 'DashboardsRow-Infrastructure'],
    ['/dashboards/infra', 'InfraWindowSelectorControl'],
    ['/dashboards/agents', 'AgentsMeasureSelectorControl'],
  ])('Given a build made for the skin, When %s opens, Then the skin draws its controls', async (route, control) => {
    await app.render(route);

    expect(await screen.findByTestId(control)).toBeTruthy();
  });
});
