import { Logger } from '@lib/logging';
import { queryOptions, useQuery } from '@tanstack/react-query';

import type { Pairing } from '../../domain/mobile';
import { queryIdentity } from '../../domain/queryIdentity';
import { useCodingAgent, type CodingAgent } from '../useCases';

function noteQuery(run: CodingAgent['run'], pair: Pairing, checkout: string, path: string) {
  return queryOptions({
    queryKey: ['coding-agent', 'workspace-note', queryIdentity(pair), checkout, path],
    queryFn: async ({ signal }) => {
      try {
        return await run({ kind: 'LoadNote', pair, checkoutId: checkout, path });
      } catch (error) {
        if (!signal.aborted) Logger.withError(error).warn('coding_agent.note_read_failed');
        throw error;
      }
    },
    refetchOnWindowFocus: false,
  });
}

export function useNoteDraft(pair: Pairing, checkout: string, path: string) {
  const { run } = useCodingAgent();
  return useQuery(noteQuery(run, pair, checkout, path));
}
