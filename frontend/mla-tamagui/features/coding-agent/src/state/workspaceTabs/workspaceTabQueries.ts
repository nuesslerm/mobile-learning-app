import { Logger } from '@lib/logging';
import { queryOptions, skipToken, useQuery } from '@tanstack/react-query';

import type { Pairing } from '../../domain/mobile';
import type { TabAgent } from '../../domain/workspaceTabs/tabs';
import { queryIdentity } from '../../domain/queryIdentity';
import { useCodingAgent, type CodingAgent } from '../useCases';

const NO_AGENTS: TabAgent[] = [];

function workspaceAgentsQuery(run: CodingAgent['run'], pair: Pairing, enabled: boolean) {
  return queryOptions({
    queryKey: ['coding-agent', 'workspace-agents', queryIdentity(pair)],
    queryFn: enabled ? async ({ signal }) => {
      try {
        return await run({ kind: 'ListTabAgents', pair });
      } catch (error) {
        if (!signal.aborted) Logger.withError(error).warn('coding_agent.workspace_agents_failed');
        throw error;
      }
    } : skipToken,
  });
}

export function useWorkspaceAgents(pair: Pairing, enabled: boolean) {
  const { run } = useCodingAgent();
  const { data = NO_AGENTS, isError } = useQuery(workspaceAgentsQuery(run, pair, enabled));
  return { agents: data, agentError: isError ? 'Could not load desktop agents.' : '' };
}

function workspaceChatsQuery(run: CodingAgent['run'], pair: Pairing, checkout: string, sheet?: 'new' | 'tabs') {
  return queryOptions({
    queryKey: ['coding-agent', 'workspace-chats', queryIdentity(pair), checkout, sheet],
    queryFn: async ({ signal }) => {
      try {
        const { sessions } = await run({ kind: 'ListSessions', pair, checkoutId: checkout, signal });
        return sessions;
      } catch (error) {
        if (!signal.aborted) Logger.withError(error).warn('coding_agent.workspace_chats_failed');
        throw error;
      }
    },
    placeholderData: (previous) => previous,
  });
}

export function useWorkspaceChats(pair: Pairing, checkout: string, sheet?: 'new' | 'tabs') {
  const { run } = useCodingAgent();
  return useQuery(workspaceChatsQuery(run, pair, checkout, sheet)).data ?? [];
}
