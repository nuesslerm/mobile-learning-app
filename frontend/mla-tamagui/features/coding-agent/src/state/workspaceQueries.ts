import { Logger } from '@lib/logging';
import { queryOptions, skipToken, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';

import type { Pairing } from '../domain/mobile';
import type { WorkspaceStatus } from '../domain/workspaceCatalog';
import type { WorkspacePatch } from '../domain/workspacePreferences';
import { queryIdentity } from '../domain/queryIdentity';
import { useCodingAgent, type CodingAgent } from './useCases';

function workspacePreferencesQuery(run: CodingAgent['run'], pair: Pairing) {
  return queryOptions({
    queryKey: ['coding-agent', 'workspace-preferences', queryIdentity(pair)],
    queryFn: async ({ signal }) => {
      try {
        return await run({ kind: 'LoadWorkspacePreferences', pair, signal });
      } catch (error) {
        if (!signal.aborted) Logger.withError(error).warn('coding_agent.workspace_preferences.load_failed');
        throw error;
      }
    },
    staleTime: Infinity,
  });
}

export function useWorkspacePreferences(pair: Pairing) {
  const { run } = useCodingAgent();
  return useQuery(workspacePreferencesQuery(run, pair));
}

export function useSaveWorkspacePreferences(pair: Pairing) {
  const { run } = useCodingAgent();
  const client = useQueryClient();
  const { queryKey } = workspacePreferencesQuery(run, pair);
  return useMutation({
    scope: { id: JSON.stringify(queryKey) },
    mutationFn: async (patch: WorkspacePatch) => {
      try {
        return await run({ kind: 'SaveWorkspacePreferences', pair, patch });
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

function workspaceStatusesQuery(run: CodingAgent['run'], pair: Pairing, enabled: boolean) {
  return queryOptions({
    queryKey: ['coding-agent', 'workspace-statuses', queryIdentity(pair)],
    queryFn: enabled ? async ({ signal }) => {
      try {
        return await run({ kind: 'ListWorkspaceStatuses', pair, signal });
      } catch (error) {
        if (!signal.aborted) Logger.withError(error).warn('coding_agent.t3.status_groups_failed');
        throw error;
      }
    } : skipToken,
  });
}

export function useWorkspaceStatuses(pair: Pairing, enabled: boolean) {
  const { run } = useCodingAgent();
  const client = useQueryClient();
  const options = workspaceStatusesQuery(run, pair, enabled);
  const query = useQuery(options);
  return {
    statuses: enabled ? query.data : undefined,
    failed: enabled && query.isError,
    reload: query.refetch,
    remember: (statuses: WorkspaceStatus[]) => client.setQueryData(options.queryKey, statuses),
  };
}
