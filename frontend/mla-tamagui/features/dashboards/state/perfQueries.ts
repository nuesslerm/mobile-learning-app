import { useQuery } from '@tanstack/react-query';

import { useDashboardsPorts } from './ports';

/** The perf report document; undefined until the gateway has answered. */
export function usePerfReport() {
  const { perfGateway } = useDashboardsPorts();
  return useQuery({ queryKey: ['dashboards', 'perf-report'], queryFn: () => perfGateway.getPerfReport() }).data;
}
