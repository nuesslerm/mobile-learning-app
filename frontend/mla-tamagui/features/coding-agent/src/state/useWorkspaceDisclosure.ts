import { Logger } from '@lib/logging';
import { queryOptions, useMutation, useMutationState, useQuery, useQueryClient } from '@tanstack/react-query';

import type { Pairing } from '../domain/mobile';
import { queryIdentity } from '../domain/queryIdentity';
import { useCodingAgent, type CodingAgent } from './useCases';

type DisclosureChange = { key: string; collapsed: boolean };

function workspaceDisclosureQuery(run: CodingAgent['run'], pair: Pairing) {
  return queryOptions({
    queryKey: ['coding-agent', 'workspace-disclosure', queryIdentity(pair)],
    queryFn: async ({ signal }) => {
      try {
        return await run({ kind: 'LoadCollapsedGroups', pair, signal });
      } catch (error) {
        if (!signal.aborted) Logger.withError(error).warn('coding_agent.workspace_disclosure.load_failed');
        throw error;
      }
    },
  });
}

export function useWorkspaceDisclosure(pair: Pairing) {
  const { run } = useCodingAgent();
  const options = workspaceDisclosureQuery(run, pair);
  const { queryKey } = options;
  const client = useQueryClient();
  const query = useQuery(options);
  const mutation = useMutation({
    mutationKey: queryKey,
    scope: { id: JSON.stringify(queryKey) },
    mutationFn: async ({ key, collapsed }: DisclosureChange) => {
      try {
        return await run({ kind: 'CollapseGroup', pair, key, collapsed });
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
