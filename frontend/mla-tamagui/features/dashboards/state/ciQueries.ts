import { useQuery } from '@tanstack/react-query';

import { useDashboards } from './useCases';

/** The CI report document; undefined until the gateway has answered. */
export function useCiReport() {
  const run = useDashboards();
  return useQuery({ queryKey: ['dashboards', 'ci-report'], queryFn: () => run({ kind: 'LoadCiReport' }) }).data;
}

export function useRunIndex() {
  const run = useDashboards();
  return useQuery({ queryKey: ['dashboards', 'ci-runs'], queryFn: () => run({ kind: 'LoadRunIndex' }) }).data;
}

export function useRunPage(runId: string) {
  const run = useDashboards();
  return useQuery({ queryKey: ['dashboards', 'ci-run', runId], queryFn: () => run({ kind: 'LoadRunPage', runId }) }).data;
}

export function useCacheCosts() {
  const run = useDashboards();
  return useQuery({ queryKey: ['dashboards', 'ci-costs'], queryFn: () => run({ kind: 'LoadCacheCosts' }) }).data;
}

/** Tells the address of a run's logs when it is asked for. */
export function useRunLogs(runId: string) {
  const run = useDashboards();
  return () => run({ kind: 'LocateRunLogs', runId });
}
