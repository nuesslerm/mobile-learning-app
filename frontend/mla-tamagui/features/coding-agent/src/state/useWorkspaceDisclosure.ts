import { Logger } from '@lib/logging';
import { queryOptions, useMutation, useMutationState, useQuery, useQueryClient } from '@tanstack/react-query';

import type { Pairing } from '../domain/mobile';
import type { T3MobilePort } from '../domain/t3Mobile';
import { queryIdentity } from '../domain/queryIdentity';

type DisclosureChange = { key: string; collapsed: boolean };

function workspaceDisclosureQuery(api: T3MobilePort, pair: Pairing) {
  return queryOptions({
    queryKey: ['coding-agent', 'workspace-disclosure', queryIdentity(api), queryIdentity(pair)],
    queryFn: async ({ signal }) => {
      try {
        return await api.workspaceDisclosure(pair, signal);
      } catch (error) {
        if (!signal.aborted) Logger.withError(error).warn('coding_agent.workspace_disclosure.load_failed');
        throw error;
      }
    },
  });
}

export function useWorkspaceDisclosure(api: T3MobilePort, pair: Pairing) {
  const options = workspaceDisclosureQuery(api, pair);
  const { queryKey } = options;
  const client = useQueryClient();
  const query = useQuery(options);
  const mutation = useMutation({
    mutationKey: queryKey,
    scope: { id: JSON.stringify(queryKey) },
    mutationFn: async ({ key, collapsed }: DisclosureChange) => {
      try {
        return await api.setWorkspaceDisclosure(pair, key, collapsed);
      } catch (error) {
        Logger.withError(error).warn('coding_agent.workspace_disclosure.save_failed');
        throw error;
      }
    },
    onMutate: () => client.cancelQueries({ queryKey, exact: true }),
    onSuccess: (confirmed) => {
      client.setQueryData(queryKey, confirmed);
    },
  });
  const pending = useMutationState({
    filters: { mutationKey: queryKey, exact: true, status: 'pending' },
    select: (edit) => edit.state.variables as DisclosureChange,
  });
  const keys = new Set(query.data);
  for (const { key, collapsed } of pending) {
    if (collapsed) keys.add(key);
    else keys.delete(key);
  }

  return {
    keys,
    ready: query.data !== undefined && !query.isFetching,
    change: (key: string, collapsed: boolean) => mutation.mutate({ key, collapsed }),
    error: mutation.isError
      ? 'Could not save collapsed workspace groups.'
      : query.isError ? 'Could not load collapsed workspace groups.' : undefined,
    reload: () => {
      mutation.reset();
      void query.refetch();
    },
  };
}
