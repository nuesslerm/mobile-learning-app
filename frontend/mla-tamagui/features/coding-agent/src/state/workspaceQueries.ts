import { Logger } from '@lib/logging';
import { queryOptions, skipToken, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';

import type { Pairing } from '../domain/mobile';
import type { T3MobilePort } from '../domain/t3Mobile';
import type { WorkspaceStatus } from '../domain/workspaceCatalog';
import type { WorkspacePatch } from '../domain/workspacePreferences';
import { queryIdentity } from '../domain/queryIdentity';

function workspacePreferencesQuery(api: T3MobilePort, pair: Pairing) {
  return queryOptions({
    queryKey: ['coding-agent', 'workspace-preferences', queryIdentity(api), queryIdentity(pair)],
    queryFn: async ({ signal }) => {
      try {
        return await api.workspacePreferences(pair, signal);
      } catch (error) {
        if (!signal.aborted) Logger.withError(error).warn('coding_agent.workspace_preferences.load_failed');
        throw error;
      }
    },
    staleTime: Infinity,
  });
}

export function useWorkspacePreferences(api: T3MobilePort, pair: Pairing) {
  return useQuery(workspacePreferencesQuery(api, pair));
}

export function useSaveWorkspacePreferences(api: T3MobilePort, pair: Pairing) {
  const client = useQueryClient();
  const { queryKey } = workspacePreferencesQuery(api, pair);
  return useMutation({
    scope: { id: JSON.stringify(queryKey) },
    mutationFn: async (patch: WorkspacePatch) => {
      try {
        return await api.saveWorkspacePreferences(pair, patch);
      } catch (error) {
        Logger.withError(error).warn('coding_agent.workspace_preferences.save_failed');
        throw error;
      }
    },
    onMutate: () => client.cancelQueries({ queryKey, exact: true }),
    onSuccess: (next) => {
      client.setQueryData(queryKey, next);
    },
  });
}

function workspaceStatusesQuery(api: T3MobilePort, pair: Pairing, enabled: boolean) {
  return queryOptions({
    queryKey: ['coding-agent', 'workspace-statuses', queryIdentity(api), queryIdentity(pair)],
    queryFn: enabled ? async ({ signal }) => {
      try {
        return await api.workspaceStatuses(pair, signal);
      } catch (error) {
        if (!signal.aborted) Logger.withError(error).warn('coding_agent.t3.status_groups_failed');
        throw error;
      }
    } : skipToken,
  });
}

export function useWorkspaceStatuses(api: T3MobilePort, pair: Pairing, enabled: boolean) {
  const client = useQueryClient();
  const options = workspaceStatusesQuery(api, pair, enabled);
  const query = useQuery(options);
  return {
    statuses: enabled ? query.data : undefined,
    failed: enabled && query.isError,
    reload: query.refetch,
    remember: (statuses: WorkspaceStatus[]) => client.setQueryData(options.queryKey, statuses),
  };
}
