import { screen } from '@lib/flow-test-harness';
import { afterAll, describe, expect, it } from 'vitest';

import { useSkinStore } from '../../app-shell/skin/skinStore';
import { app } from './app';

describe.each(['tamagui', 'orca'] as const)('Dashboards and the service report under the %s skin', (skin) => {
  afterAll(() => {
    useSkinStore.setState({ skin: 'tamagui' });
  });

  it.each([
    ['/dashboards', 'DashboardsRow-Infrastructure'],
    ['/dashboards/infra', 'InfraWindowSelectorControl'],
    ['/dashboards/agents', 'AgentsMeasureSelectorControl'],
    ['/service-report', 'ServiceReportScreen-RefreshButton'],
  ])('Given the skin is chosen, When %s opens, Then the skin draws its controls', async (route, control) => {
    useSkinStore.setState({ skin });

    await app.render(route);

    expect(await screen.findByTestId(control)).toBeTruthy();
  });
});
