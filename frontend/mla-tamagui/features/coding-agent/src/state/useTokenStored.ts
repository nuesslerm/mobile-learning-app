import { Logger } from '@lib/logging';
import { queryOptions, useQuery, useQueryClient } from '@tanstack/react-query';

import { useCodingAgent, type CodingAgent } from './useCases';

function tokenStoredQuery(run: CodingAgent['run']) {
  return queryOptions({
    queryKey: ['coding-agent', 'token-stored'],
    queryFn: async () => {
      try {
        return (await run({ kind: 'LoadToken' })) !== null;
      } catch (error) {
        Logger.withError(error).warn('coding-agent.settings.token_status_failed');
        throw error;
      }
    },
    networkMode: 'always',
  });
}

const storedTokenKey = ['coding-agent', 'token'] as const;

/** The saved token, for the settings field to start from; it leaves memory with the field. */
export function useStoredToken() {
  const { run } = useCodingAgent();
  const client = useQueryClient();
  const stored = useQuery({
    queryKey: storedTokenKey,
    queryFn: async () => {
      try {
        return (await run({ kind: 'LoadToken' })) ?? '';
      } catch (error) {
        Logger.withError(error).warn('coding-agent.settings.token_read_failed');
        throw error;
      }
    },
    networkMode: 'always',
    gcTime: 0,
    placeholderData: '',
  }).data;
  const save = async (token: string) => {
    await run({ kind: 'SaveToken', token });
    client.setQueryData(storedTokenKey, token);
    client.setQueryData(tokenStoredQuery(run).queryKey, token.length > 0);
  };
  return { stored, save };
}

export function useTokenStored(): boolean | null {
  const { run } = useCodingAgent();
  return useQuery(tokenStoredQuery(run)).data ?? null;
}
