import { Logger } from '@lib/logging';
import { queryOptions, skipToken, useQuery } from '@tanstack/react-query';

import type { Pairing } from '../../domain/mobile';
import type { T3MobilePort } from '../../domain/t3Mobile';
import type { TabAgent, WorkspaceTabsPort } from '../../domain/workspaceTabs/tabs';
import { queryIdentity } from '../../domain/queryIdentity';

const NO_AGENTS: TabAgent[] = [];

function workspaceAgentsQuery(api: WorkspaceTabsPort, pair: Pairing, enabled: boolean) {
  return queryOptions({
    queryKey: ['coding-agent', 'workspace-agents', queryIdentity(api), queryIdentity(pair)],
    queryFn: enabled ? async ({ signal }) => {
      try {
        return await api.agents(pair);
      } catch (error) {
        if (!signal.aborted) Logger.withError(error).warn('coding_agent.workspace_agents_failed');
        throw error;
      }
    } : skipToken,
  });
}

export function useWorkspaceAgents(api: WorkspaceTabsPort, pair: Pairing, enabled: boolean) {
  const { data = NO_AGENTS, isError } = useQuery(workspaceAgentsQuery(api, pair, enabled));
  return { agents: data, agentError: isError ? 'Could not load desktop agents.' : '' };
}

function workspaceChatsQuery(api: T3MobilePort, pair: Pairing, checkout: string, sheet?: 'new' | 'tabs') {
  return queryOptions({
    queryKey: ['coding-agent', 'workspace-chats', queryIdentity(api), queryIdentity(pair), checkout, sheet],
    queryFn: async ({ signal }) => {
      try {
        const { sessions } = await api.checkoutSessions(pair, checkout, signal);
        return sessions;
      } catch (error) {
        if (!signal.aborted) Logger.withError(error).warn('coding_agent.workspace_chats_failed');
        throw error;
      }
    },
    placeholderData: (previous) => previous,
  });
}

export function useWorkspaceChats(api: T3MobilePort, pair: Pairing, checkout: string, sheet?: 'new' | 'tabs') {
  return useQuery(workspaceChatsQuery(api, pair, checkout, sheet)).data ?? [];
}
