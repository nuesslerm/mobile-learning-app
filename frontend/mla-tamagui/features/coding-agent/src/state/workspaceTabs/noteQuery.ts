import { Logger } from '@lib/logging';
import { queryOptions, useQuery } from '@tanstack/react-query';

import type { Pairing } from '../../domain/mobile';
import type { WorkspaceTabsPort } from '../../domain/workspaceTabs/tabs';
import { queryIdentity } from '../../domain/queryIdentity';

function noteQuery(api: WorkspaceTabsPort, pair: Pairing, checkout: string, path: string) {
  return queryOptions({
    queryKey: ['coding-agent', 'workspace-note', queryIdentity(api), queryIdentity(pair), checkout, path],
    queryFn: async ({ signal }) => {
      try {
        const [file, pending] = await Promise.all([api.read(pair, checkout, path), api.draft(pair, checkout, path)]);
        return {
          draft: pending ?? { previous: file.content, content: file.content },
          conflict: pending !== null && pending.previous !== file.content,
        };
      } catch (error) {
        if (!signal.aborted) Logger.withError(error).warn('coding_agent.note_read_failed');
        throw error;
      }
    },
    refetchOnWindowFocus: false,
  });
}

export function useNoteDraft(api: WorkspaceTabsPort, pair: Pairing, checkout: string, path: string) {
  return useQuery(noteQuery(api, pair, checkout, path));
}
