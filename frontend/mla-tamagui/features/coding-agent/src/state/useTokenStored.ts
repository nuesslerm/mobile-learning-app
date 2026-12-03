import { Logger } from '@lib/logging';
import { queryOptions, useQuery, useQueryClient } from '@tanstack/react-query';

import type { TokenStorePort } from '../domain/ports';

function tokenStoredQuery(port: TokenStorePort) {
  return queryOptions({
    queryKey: ['coding-agent', 'token-stored'],
    queryFn: async () => {
      try {
        return (await port.read()) !== null;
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
export function useStoredToken(port: TokenStorePort) {
  const client = useQueryClient();
  const stored = useQuery({
    queryKey: storedTokenKey,
    queryFn: async () => {
      try {
        return (await port.read()) ?? '';
      } catch (error) {
        Logger.withError(error).warn('coding-agent.settings.token_read_failed');
        throw error;
      }
    },
    networkMode: 'always',
    gcTime: 0,
    placeholderData: '',
  }).data;
  const saved = (token: string) => {
    client.setQueryData(storedTokenKey, token);
    client.setQueryData(tokenStoredQuery(port).queryKey, token.length > 0);
  };
  return { stored, saved };
}

export function useTokenStored(port: TokenStorePort): boolean | null {
  return useQuery(tokenStoredQuery(port)).data ?? null;
}
