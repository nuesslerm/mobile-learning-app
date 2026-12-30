import { useQuery } from '@tanstack/react-query';

import { useDashboardsPorts } from './ports';

/** The CI report document; undefined until the gateway has answered. */
export function useCiReport() {
  const { ciGateway } = useDashboardsPorts();
  return useQuery({ queryKey: ['dashboards', 'ci-report'], queryFn: () => ciGateway.getCiReport() }).data;
}

export function useRunIndex() {
  const { ciGateway } = useDashboardsPorts();
  return useQuery({ queryKey: ['dashboards', 'ci-runs'], queryFn: () => ciGateway.getRunIndex() }).data;
}

export function useRunPage(runId: string) {
  const { ciGateway } = useDashboardsPorts();
  return useQuery({ queryKey: ['dashboards', 'ci-run', runId], queryFn: () => ciGateway.getRunPage(runId) }).data;
}

export function useCacheCosts() {
  const { ciGateway } = useDashboardsPorts();
  return useQuery({ queryKey: ['dashboards', 'ci-costs'], queryFn: () => ciGateway.getCosts() }).data;
}

export const useRunLogsUrl = (runId: string) => useDashboardsPorts().ciGateway.runLogsUrl(runId);
