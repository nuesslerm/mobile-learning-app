import { tracedPort } from '@lib/tracing';
import { appConfig } from '@lib/app-config';
import { overrideKey, useDependencyOverrides } from '@lib/app-di';
import { ContextBoundary } from '@lib/app-platform';
import { QueryClientProvider } from '@tanstack/react-query';
import { useMemo, type ReactNode } from 'react';

import { createHttpCiGateway } from '../data/ciGateway';
import { createHttpFlowGateway } from '../data/flowGateway';
import { createHttpPerfGateway } from '../data/perfGateway';
import { createHttpReportingGateway } from '../data/reportingGateway';
import type { DashboardsPorts } from '../domain/ports';
import { DashboardsPortsProvider } from '../state/ports';
import { createDashboardsQueryClient } from '../state/queryClient';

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
  const { ports, client } = useMemo(() => ({ ports: createDefaultPorts(overrides), client: createDashboardsQueryClient() }), [overrides]);
  return (
    <ContextBoundary name="dashboards">
      <QueryClientProvider client={client}>
        <DashboardsPortsProvider value={ports}>{children}</DashboardsPortsProvider>
      </QueryClientProvider>
    </ContextBoundary>
  );
}
