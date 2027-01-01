import {
  routerHarness,
  screen,
  userEvent,
  waitFor,
} from '@lib/flow-test-harness';
import { describe, expect, it } from 'vitest';

import { createFixtureReportingGateway, createHttpReportingGateway } from '../../data/reportingGateway';
import { readyReporting } from '../../testing/reporting';

import { app } from '../../../../tests/flow/app';

const readyGateway = createFixtureReportingGateway(readyReporting);
const notConfiguredGateway = createHttpReportingGateway(undefined);

describe('Agent dashboards flow (fixture gateway, no network)', () => {
  it('given a ready fixture with two plans on one day, when the agents dashboard renders, then the overview shows one segment per plan for that day', async () => {
    await app.render('/dashboards/agents', {
      overrides: { dashboards: { reportingGateway: readyGateway } },
    });

    await waitFor(() => {
      expect(screen.getByTestId('AgentsOverviewChart-Bar-0-Label')).toBeTruthy();
    });

    expect(
      screen.getByTestId('AgentsOverviewChart-Bar-0-Label').textContent
    ).toBe('09-12');
    expect(
      screen.getByTestId('AgentsOverviewChart-Bar-0-Segment-0').textContent
    ).toContain('coding-agent');
    expect(
      screen.getByTestId('AgentsOverviewChart-Bar-0-Segment-1').textContent
    ).toContain('settings-screen');
    expect(
      screen.queryByTestId('AgentsOverviewChart-Bar-0-Segment-2')
    ).toBeNull();
    expect(
      screen.getByTestId('AgentsDashboardScreen-OverviewSummary').textContent
    ).toBe('2 plans · 7 of 9 runIds joined to a run record');
  });

  it('given a plan segment pressed at the overview, when the chart is tapped, then the view descends to that plan’s units (asserted on the rendered unit titles, not on a testID existing)', async () => {
    await app.render('/dashboards/agents', {
      overrides: { dashboards: { reportingGateway: readyGateway } },
    });

    await waitFor(() => {
      expect(
        screen.getByTestId('AgentsOverviewChart-Bar-0-Segment-0')
      ).toBeTruthy();
    });

    await userEvent.click(
      screen.getByTestId('AgentsOverviewChart-Bar-0-Segment-0')
    );

    await waitFor(() => {
      expect(
        screen.getByText('The gateway to the reporting service')
      ).toBeTruthy();
    });

    expect(
      screen.getByText('The plan bars join the unresolved count')
    ).toBeTruthy();
    expect(screen.getByTestId('AgentsDetailTitle').textContent).toContain(
      'units'
    );
    expect(screen.getByText('09-12 · coding-agent')).toBeTruthy();
  });

  it('given a unit with unresolved runIds at the plan level, when its bar renders, then the unresolved count is shown', async () => {
    await app.render('/dashboards/agents', {
      overrides: { dashboards: { reportingGateway: readyGateway } },
    });

    await waitFor(() => {
      expect(
        screen.getByTestId('AgentsOverviewChart-Bar-0-Segment-0')
      ).toBeTruthy();
    });

    await userEvent.click(
      screen.getByTestId('AgentsOverviewChart-Bar-0-Segment-0')
    );

    await waitFor(() => {
      expect(screen.getByText('2 unresolved')).toBeTruthy();
    });
  });

  it('given the drill-down has reached the leaf unit chart, when a run segment is pressed, then navigation was requested for the run route', async () => {
    const router = routerHarness();
    await app.render('/dashboards/agents', {
      overrides: { dashboards: { reportingGateway: readyGateway } },
    });

    await waitFor(() => {
      expect(
        screen.getByTestId('AgentsOverviewChart-Bar-0-Segment-0')
      ).toBeTruthy();
    });
    await userEvent.click(
      screen.getByTestId('AgentsOverviewChart-Bar-0-Segment-0')
    );

    await waitFor(() => {
      expect(
        screen.getByTestId('AgentsPlanChart-Bar-0-Segment-0')
      ).toBeTruthy();
    });
    await userEvent.click(
      screen.getByTestId('AgentsPlanChart-Bar-0-Segment-0')
    );

    await waitFor(() => {
      expect(
        screen.getByTestId('AgentsUnitChart-Bar-0-Segment-0')
      ).toBeTruthy();
    });
    await userEvent.click(
      screen.getByTestId('AgentsUnitChart-Bar-0-Segment-0')
    );

    expect(router.lastPush()).toBe('/coding-agent/runs/run-001');
  });

  it('given an open unit, when each parent breadcrumb is pressed, then the matching plan and overview return', async () => {
    const session = await app.render('/dashboards/agents', {
      overrides: { dashboards: { reportingGateway: readyGateway } },
    });

    await session.findByTestId('AgentsOverviewChart-Bar-0-Segment-0');
    await session.tap('AgentsOverviewChart-Bar-0-Segment-0');
    await session.findByTestId('AgentsPlanChart-Bar-0-Segment-0');
    await session.tap('AgentsPlanChart-Bar-0-Segment-0');
    await waitFor(() => {
      expect(screen.getByTestId('AgentsDetailTitle').textContent).toContain('runs');
    });

    await session.tap('AgentsBreadcrumb-1');
    await waitFor(() => {
      expect(screen.getByTestId('AgentsDetailTitle').textContent).toContain('units');
    });
    expect(screen.getByText('The gateway to the reporting service')).toBeTruthy();

    await session.tap('AgentsBreadcrumb-0');
    await waitFor(() => {
      expect(screen.getByTestId('AgentsDashboardScreen-OverviewSummary')).toBeTruthy();
    });
    expect(screen.queryByTestId('AgentsDetailCard')).toBeNull();
  });

  it('given a not-configured gateway, when each dashboard renders, then it states the reason and draws no chart', async () => {
    await app.render('/dashboards/agents', {
      overrides: { dashboards: { reportingGateway: notConfiguredGateway } },
    });
    await waitFor(() => {
      expect(
        screen.getByTestId('AgentsDashboardScreen-NotConfigured')
      ).toBeTruthy();
    });
    expect(
      screen.getByTestId('AgentsDashboardScreen-NotConfigured').textContent
    ).toContain('Reporting service is not configured');
    expect(screen.queryByTestId('AgentsOverviewChart')).toBeNull();

    await app.render('/dashboards/infra', {
      overrides: { dashboards: { reportingGateway: notConfiguredGateway } },
    });
    await waitFor(() => {
      expect(
        screen.getByTestId('InfraDashboardScreen-NotConfigured')
      ).toBeTruthy();
    });
    expect(
      screen.getByTestId('InfraDashboardScreen-NotConfigured').textContent
    ).toContain('Reporting service is not configured');
    expect(screen.queryByTestId('InfraHostCpuChart')).toBeNull();
  });
});
