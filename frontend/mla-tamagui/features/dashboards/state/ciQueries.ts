import { useQuery } from '@tanstack/react-query';

import { useDashboardsPorts } from './ports';

/** The CI report document; undefined until the gateway has answered. */
export function useCiReport() {
  const { ciGateway } = useDashboardsPorts();
  return useQuery({ queryKey: ['dashboards', 'ci-report'], queryFn: () => ciGateway.getCiReport() }).data;
}
