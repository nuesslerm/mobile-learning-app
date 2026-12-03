import { Logger } from '@lib/logging';
import { queryOptions, skipToken, useQuery } from '@tanstack/react-query';

import type { DispatchRunDetail, DispatchRunMeta } from '../domain';
import type { DispatchRunsGateway } from '../domain/ports';
import { useCodingAgentPorts } from './ports';

const LIST_POLL_MS = 5000;
const DETAIL_POLL_MS = 1500;
const EMPTY_RUNS: DispatchRunMeta[] = [];
type DispatchRunsStatus = 'idle' | 'loading' | 'ready' | 'error';

function dispatchRunsQuery(gateway: DispatchRunsGateway | undefined) {
  const queryKey = ['coding-agent', 'dispatch-runs', 'list'] as const;
  return queryOptions({
    queryKey,
    queryFn: gateway ? async ({ client }) => {
      const previous = client.getQueryState<DispatchRunMeta[]>(queryKey);
      const started = Date.now();
      try {
        const runs = await gateway.listRuns();
        if (previous?.status !== 'success' || previous.data?.length !== runs.length) {
          Logger.info('coding-agent.dispatch_runs.loaded', { op: 'listRuns', count: runs.length, ms: Date.now() - started });
        }
        return runs;
      } catch (error) {
        Logger.withError(error).withMetadata({ op: 'loadRuns' }).debug('coding-agent.store.dispatch_runs.load_runs_failed');
        throw error;
      }
    } : skipToken,
    refetchInterval: gateway ? LIST_POLL_MS : false,
    refetchIntervalInBackground: true,
  });
}

function dispatchRunQuery(gateway: DispatchRunsGateway | undefined, runId: string) {
  const queryKey = ['coding-agent', 'dispatch-runs', 'detail', runId] as const;
  return queryOptions({
    queryKey,
    queryFn: gateway ? async ({ client }) => {
      const previous = client.getQueryState<DispatchRunDetail>(queryKey);
      const started = Date.now();
      try {
        const detail = await gateway.getRun(runId);
        if (previous?.status !== 'success' || previous.data?.status !== detail.status) {
          Logger.info('coding-agent.dispatch_runs.loaded', { op: 'getRun', runId, status: detail.status, ms: Date.now() - started });
        }
        return detail;
      } catch (error) {
        Logger.withError(error).withMetadata({ op: 'loadRun', runId }).debug('coding-agent.store.dispatch_runs.load_run_failed');
        throw error;
      }
    } : skipToken,
    refetchInterval: (query) => query.state.data?.status === 'running' ? DETAIL_POLL_MS : false,
    refetchIntervalInBackground: true,
  });
}

function runStatus(status: 'pending' | 'success' | 'error', enabled: boolean): DispatchRunsStatus {
  if (!enabled) return 'idle';
  if (status === 'pending') return 'loading';
  return status === 'success' ? 'ready' : 'error';
}

export function useDispatchRuns() {
  const { gateway } = useCodingAgentPorts().dispatchRuns;
  const query = useQuery(dispatchRunsQuery(gateway));
  return {
    runs: query.data ?? EMPTY_RUNS,
    status: runStatus(query.status, gateway !== undefined),
    error: query.error?.message,
    enabled: gateway !== undefined,
  };
}

export function useDispatchRun(runId: string) {
  const { gateway } = useCodingAgentPorts().dispatchRuns;
  const query = useQuery(dispatchRunQuery(gateway, runId));
  return {
    detail: query.data,
    status: runStatus(query.status, gateway !== undefined),
    error: query.error?.message,
  };
}
