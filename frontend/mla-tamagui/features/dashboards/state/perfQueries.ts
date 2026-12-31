import { useQuery } from '@tanstack/react-query';

import { useDashboards } from './useCases';

/** The perf report document; undefined until the gateway has answered. */
export function usePerfReport() {
  const run = useDashboards();
  return useQuery({ queryKey: ['dashboards', 'perf-report'], queryFn: () => run({ kind: 'LoadPerfReport' }) }).data;
}
