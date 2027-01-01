import { Logger } from '@lib/logging';
import { queryOptions, skipToken, useQuery } from '@tanstack/react-query';

import type { DispatchRunDetail, DispatchRunMeta } from '../domain';
import { useCodingAgent, type CodingAgent } from './useCases';

const LIST_POLL_MS = 5000;
const DETAIL_POLL_MS = 1500;
const EMPTY_RUNS: DispatchRunMeta[] = [];
type DispatchRunsStatus = 'idle' | 'loading' | 'ready' | 'error';

function dispatchRunsQuery({ run, hasDispatchRuns }: CodingAgent) {
  const queryKey = ['coding-agent', 'dispatch-runs', 'list'] as const;
  return queryOptions({
    queryKey,
    queryFn: hasDispatchRuns ? async ({ client }) => {
      const previous = client.getQueryState<DispatchRunMeta[]>(queryKey);
      const started = Date.now();
      try {
        const runs = await run({ kind: 'ListDispatchRuns' });
        if (previous?.status !== 'success' || previous.data?.length !== runs.length) {
          Logger.info('coding-agent.dispatch_runs.loaded', { op: 'listRuns', count: runs.length, ms: Date.now() - started });
        }
        return runs;
      } catch (error) {
        Logger.withError(error).withMetadata({ op: 'loadRuns' }).debug('coding-agent.store.dispatch_runs.load_runs_failed');
        throw error;
      }
    } : skipToken,
    refetchInterval: hasDispatchRuns ? LIST_POLL_MS : false,
    refetchIntervalInBackground: true,
  });
}

function dispatchRunQuery({ run, hasDispatchRuns }: CodingAgent, runId: string) {
  const queryKey = ['coding-agent', 'dispatch-runs', 'detail', runId] as const;
  return queryOptions({
    queryKey,
    queryFn: hasDispatchRuns ? async ({ client }) => {
      const previous = client.getQueryState<DispatchRunDetail>(queryKey);
      const started = Date.now();
      try {
        const detail = await run({ kind: 'LoadDispatchRun', runId });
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
  const codingAgent = useCodingAgent();
  const query = useQuery(dispatchRunsQuery(codingAgent));
  return {
    runs: query.data ?? EMPTY_RUNS,
    status: runStatus(query.status, codingAgent.hasDispatchRuns),
    error: query.error?.message,
    enabled: codingAgent.hasDispatchRuns,
  };
}

export function useDispatchRun(runId: string) {
  const codingAgent = useCodingAgent();
  const query = useQuery(dispatchRunQuery(codingAgent, runId));
  return {
    detail: query.data,
    status: runStatus(query.status, codingAgent.hasDispatchRuns),
    error: query.error?.message,
  };
}
