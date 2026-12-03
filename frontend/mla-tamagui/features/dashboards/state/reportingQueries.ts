import { skipToken, useQuery } from '@tanstack/react-query';

import type { SeriesWindow } from '../domain/ports';

import { useDashboardsPorts } from './ports';

/** The plans report; undefined until it has answered. */
export function usePlans() {
  const { reportingGateway } = useDashboardsPorts();
  return useQuery({ queryKey: ['dashboards', 'plans'], queryFn: () => reportingGateway.getPlans() }).data;
}

/** One plan's report; undefined while no plan is chosen or it has not answered. */
export function usePlanDetail(slug: string | null) {
  const { reportingGateway } = useDashboardsPorts();
  return useQuery({
    queryKey: ['dashboards', 'plan', slug],
    queryFn: slug === null ? skipToken : () => reportingGateway.getPlanDetail(slug),
  }).data;
}

/** The current metrics and when they arrived, for the "data is N old" line. */
export function useMetricsCurrent() {
  const { reportingGateway } = useDashboardsPorts();
  return useQuery({
    queryKey: ['dashboards', 'metrics-current'],
    queryFn: async () => ({ result: await reportingGateway.getMetricsCurrent(), at: Date.now() }),
  }).data;
}

/** Series, current samples and headroom of one window; undefined until all three have answered. */
export function useInfraMetrics(window: SeriesWindow) {
  const { reportingGateway } = useDashboardsPorts();
  return useQuery({
    queryKey: ['dashboards', 'infra', window],
    queryFn: () => Promise.all([
      reportingGateway.getMetricsSeries(window),
      reportingGateway.getMetricsCurrent(),
      reportingGateway.getHeadroom(),
    ]),
  }).data;
}
