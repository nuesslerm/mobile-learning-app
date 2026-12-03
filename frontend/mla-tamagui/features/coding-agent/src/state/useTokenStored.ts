import { Logger } from '@lib/logging';
import { queryOptions, useQuery } from '@tanstack/react-query';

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

export function useTokenStored(port: TokenStorePort): boolean | null {
  return useQuery(tokenStoredQuery(port)).data ?? null;
}
