import { Logger } from '@lib/logging';
import { queryOptions, skipToken, useQuery, useQueryClient } from '@tanstack/react-query';

import type { Pairing } from '../domain/mobile';
import { WorktreeMissing } from '../domain/t3Mobile';
import type { WorkspaceCatalog } from '../domain/workspaceCatalog';
import { queryIdentity } from '../domain/queryIdentity';
import { useCodingAgent, type CodingAgent } from './useCases';

const REFRESH_MS = 30_000;

function savedPairQuery(run: CodingAgent['run']) {
  return queryOptions({
    queryKey: ['coding-agent', 'saved-pair'],
    queryFn: async () => {
      try {
        return await run({ kind: 'LoadPairing' });
      } catch (error) {
        Logger.withError(error).warn('coding_agent.t3.restore_failed');
        throw error;
      }
    },
    networkMode: 'always',
    staleTime: Infinity,
  });
}

export function useSavedPair() {
  const { run } = useCodingAgent();
  const client = useQueryClient();
  const options = savedPairQuery(run);
  const query = useQuery(options);
  return { pair: query.isError ? null : query.data, failed: query.isError, remember: (pair: Pairing) => client.setQueryData(options.queryKey, pair) };
}

function shouldReconnect(_failures: number, error: Error): boolean {
  return !(error instanceof WorktreeMissing);
}

function reconnectDelay(attempt: number): number {
  return Math.min(1000 * 2 ** attempt, 15_000);
}

function homeQuery(run: CodingAgent['run'], pair: Pairing | null | undefined, enabled: boolean) {
  return queryOptions({
    queryKey: ['coding-agent', 't3-home', pair ? queryIdentity(pair) : null],
    queryFn: pair && enabled ? async ({ signal }) => {
      try {
        return await run({ kind: 'LoadHome', pair, signal });
      } catch (error) {
        if (!signal.aborted) Logger.withError(error).warn('coding_agent.t3.connection_failed');
        throw error;
      }
    } : skipToken,
    refetchInterval: enabled ? REFRESH_MS : false,
    refetchIntervalInBackground: true,
    retry: shouldReconnect,
    retryDelay: reconnectDelay,
  });
}

function catalogQuery(run: CodingAgent['run'], pair: Pairing | null | undefined, enabled: boolean) {
  return queryOptions({
    queryKey: ['coding-agent', 't3-catalog', pair ? queryIdentity(pair) : null],
    queryFn: pair && enabled ? async ({ signal }) => {
      try {
        return await run({ kind: 'ListWorkspaces', pair, signal });
      } catch (error) {
        if (!signal.aborted) Logger.withError(error).warn('coding_agent.t3.connection_failed');
        throw error;
      }
    } : skipToken,
    refetchInterval: enabled ? REFRESH_MS : false,
    refetchIntervalInBackground: true,
    retry: shouldReconnect,
    retryDelay: reconnectDelay,
  });
}

export function useT3Home(pair: Pairing | null | undefined, enabled: boolean) {
  const { run } = useCodingAgent();
  return useQuery(homeQuery(run, pair, enabled));
}

export function useT3Catalog(pair: Pairing | null | undefined, enabled: boolean) {
  const { run } = useCodingAgent();
  const client = useQueryClient();
  const options = catalogQuery(run, pair, enabled);
  const query = useQuery(options);
  return {
    query,
    replace: (value: WorkspaceCatalog | ((current?: WorkspaceCatalog) => WorkspaceCatalog | undefined)) => {
      void client.cancelQueries({ queryKey: options.queryKey, exact: true });
      client.setQueryData(options.queryKey, value);
    },
  };
}
