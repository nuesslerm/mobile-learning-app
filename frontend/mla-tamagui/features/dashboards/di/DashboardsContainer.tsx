import { tracedPort } from '@lib/tracing';
import { appConfig } from '@lib/app-config';
import { overrideKey, useDependencyOverrides } from '@lib/app-di';
import { ContextBoundary } from '@lib/app-platform';
import { bindUseCases } from '@lib/use-case';
import { QueryClientProvider } from '@tanstack/react-query';
import { useMemo, type ReactNode } from 'react';

import { createHttpCiGateway } from '../data/ciGateway';
import { createHttpFlowGateway } from '../data/flowGateway';
import { createHttpPerfGateway } from '../data/perfGateway';
import { createHttpReportingGateway } from '../data/reportingGateway';
import type { DashboardsPorts } from '../domain/ports';
import { dashboardsHandlers, DashboardsProvider } from '../state/useCases';
import { createDashboardsQueryClient } from './queryClient';

export const DASHBOARDS_OVERRIDES = overrideKey<DashboardsPorts>('dashboards');

export function createDefaultPorts(overrides: Partial<DashboardsPorts> = {}): DashboardsPorts {
  return {
    reportingGateway: tracedPort(overrides.reportingGateway ?? createHttpReportingGateway(appConfig.reportingBaseUrl), 'reporting_gateway'),
    perfGateway: tracedPort(overrides.perfGateway ?? createHttpPerfGateway(appConfig.perfReportUrl), 'perf_gateway'),
    flowGateway: tracedPort(overrides.flowGateway ?? createHttpFlowGateway(), 'flow_gateway'),
    ciGateway: tracedPort(overrides.ciGateway ?? createHttpCiGateway(appConfig.ciReportUrl), 'ci_gateway'),
  };
}

export function DashboardsContainer({ children }: { children: ReactNode }) {
  const overrides = useDependencyOverrides(DASHBOARDS_OVERRIDES);
  const { run, client } = useMemo(() => ({ run: bindUseCases(dashboardsHandlers, createDefaultPorts(overrides)), client: createDashboardsQueryClient() }), [overrides]);
  return (
    <ContextBoundary name="dashboards">
      <QueryClientProvider client={client}>
        <DashboardsProvider value={run}>{children}</DashboardsProvider>
      </QueryClientProvider>
    </ContextBoundary>
  );
}
