import { Logger } from '@lib/logging';
import { queryOptions, skipToken, useQuery, useQueryClient } from '@tanstack/react-query';

import type { Pairing } from '../domain/mobile';
import { WorktreeMissing, type T3MobilePort } from '../domain/t3Mobile';
import type { WorkspaceCatalog } from '../domain/workspaceCatalog';
import { queryIdentity } from '../domain/queryIdentity';

const REFRESH_MS = 30_000;

function savedPairQuery(api: T3MobilePort) {
  return queryOptions({
    queryKey: ['coding-agent', 'saved-pair', queryIdentity(api)],
    queryFn: async () => {
      try {
        return await api.restore();
      } catch (error) {
        Logger.withError(error).warn('coding_agent.t3.restore_failed');
        throw error;
      }
    },
    networkMode: 'always',
    staleTime: Infinity,
  });
}

export function useSavedPair(api: T3MobilePort) {
  const client = useQueryClient();
  const options = savedPairQuery(api);
  const query = useQuery(options);
  return { pair: query.isError ? null : query.data, failed: query.isError, remember: (pair: Pairing) => client.setQueryData(options.queryKey, pair) };
}

function shouldReconnect(_failures: number, error: Error): boolean {
  return !(error instanceof WorktreeMissing);
}

function reconnectDelay(attempt: number): number {
  return Math.min(1000 * 2 ** attempt, 15_000);
}

function homeQuery(api: T3MobilePort, pair: Pairing | null | undefined, enabled: boolean) {
  return queryOptions({
    queryKey: ['coding-agent', 't3-home', queryIdentity(api), pair ? queryIdentity(pair) : null],
    queryFn: pair && enabled ? async ({ signal }) => {
      try {
        return await api.home(pair, signal);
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

function catalogQuery(api: T3MobilePort, pair: Pairing | null | undefined, enabled: boolean) {
  return queryOptions({
    queryKey: ['coding-agent', 't3-catalog', queryIdentity(api), pair ? queryIdentity(pair) : null],
    queryFn: pair && enabled ? async ({ signal }) => {
      try {
        return await api.workspaces(pair, signal);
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

export function useT3Home(api: T3MobilePort, pair: Pairing | null | undefined, enabled: boolean) {
  return useQuery(homeQuery(api, pair, enabled));
}

export function useT3Catalog(api: T3MobilePort, pair: Pairing | null | undefined, enabled: boolean) {
  const client = useQueryClient();
  const options = catalogQuery(api, pair, enabled);
  const query = useQuery(options);
  return {
    query,
    replace: (value: WorkspaceCatalog | ((current?: WorkspaceCatalog) => WorkspaceCatalog | undefined)) => {
      void client.cancelQueries({ queryKey: options.queryKey, exact: true });
      client.setQueryData(options.queryKey, value);
    },
  };
}
