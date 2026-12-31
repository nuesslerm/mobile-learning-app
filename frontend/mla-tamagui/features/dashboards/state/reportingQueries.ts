import { skipToken, useQuery } from '@tanstack/react-query';

import type { SeriesWindow } from '../domain/ports';

import { useDashboards } from './useCases';

/** The plans report; undefined until it has answered. */
export function usePlans() {
  const run = useDashboards();
  return useQuery({ queryKey: ['dashboards', 'plans'], queryFn: () => run({ kind: 'LoadPlans' }) }).data;
}

/** One plan's report; undefined while no plan is chosen or it has not answered. */
export function usePlanDetail(slug: string | null) {
  const run = useDashboards();
  return useQuery({
    queryKey: ['dashboards', 'plan', slug],
    queryFn: slug === null ? skipToken : () => run({ kind: 'LoadPlanDetail', slug }),
  }).data;
}

/** The current metrics and when they arrived, for the "data is N old" line. */
export function useMetricsCurrent() {
  const run = useDashboards();
  return useQuery({
    queryKey: ['dashboards', 'metrics-current'],
    queryFn: () => run({ kind: 'LoadCurrentMetrics' }),
  }).data;
}

/** Series, current samples and headroom of one window; undefined until all three have answered. */
export function useInfraMetrics(window: SeriesWindow) {
  const run = useDashboards();
  return useQuery({
    queryKey: ['dashboards', 'infra', window],
    queryFn: () => run({ kind: 'LoadInfraMetrics', window }),
  }).data;
}
