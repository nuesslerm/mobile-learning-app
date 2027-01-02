import type { UseCases } from '@lib/use-case';
import { createContext, useContext, type ReactNode } from 'react';

import { loadCacheCostsHandler, loadCiReportHandler, loadRunIndexHandler, loadRunPageHandler, locateRunLogsHandler } from './ci';
import { loadFlowCatalogHandler, loadFlowFixtureHandler } from './flows';
import { loadCurrentMetricsHandler, loadInfraMetricsHandler } from './infra';
import { loadPerfReportHandler } from './perf';
import { loadPlanDetailHandler, loadPlansHandler } from './plans';

export const dashboardsHandlers = {
  LoadPlans: loadPlansHandler,
  LoadPlanDetail: loadPlanDetailHandler,
  LoadCurrentMetrics: loadCurrentMetricsHandler,
  LoadInfraMetrics: loadInfraMetricsHandler,
  LoadPerfReport: loadPerfReportHandler,
  LoadCiReport: loadCiReportHandler,
  LoadRunIndex: loadRunIndexHandler,
  LoadRunPage: loadRunPageHandler,
  LoadCacheCosts: loadCacheCostsHandler,
  LocateRunLogs: locateRunLogsHandler,
  LoadFlowCatalog: loadFlowCatalogHandler,
  LoadFlowFixture: loadFlowFixtureHandler,
};
export type DashboardsUseCases = UseCases<typeof dashboardsHandlers>;

const DashboardsContext = createContext<DashboardsUseCases | null>(null);

export function DashboardsProvider({ value, children }: { value: DashboardsUseCases; children: ReactNode }) {
  return <DashboardsContext.Provider value={value}>{children}</DashboardsContext.Provider>;
}

/** Runs a use case of the dashboards. */
export function useDashboards(): DashboardsUseCases {
  const run = useContext(DashboardsContext);
  if (!run) throw new Error('DashboardsProvider missing');
  return run;
}
