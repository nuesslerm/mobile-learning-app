import { Logger } from '@lib/logging';
import { queryOptions, skipToken, useQuery } from '@tanstack/react-query';

import type { Pairing } from '../domain/mobile';
import type { T3MobilePort } from '../domain/t3Mobile';
import type { WorkspaceTabsPort } from '../domain/workspaceTabs/tabs';
import { queryIdentity } from '../domain/queryIdentity';

function checkoutQuery(
  api: T3MobilePort,
  pair: Pairing | null | undefined,
  threadId: string | undefined,
  checkoutId: string | undefined,
  enabled: boolean,
) {
  return queryOptions({
    queryKey: ['coding-agent', 'thread-checkout', queryIdentity(api), pair ? queryIdentity(pair) : null, threadId, checkoutId],
    queryFn: pair && threadId && enabled ? async ({ signal }) => {
      try {
        return await api.threadCheckout(pair, threadId, checkoutId, signal);
      } catch (error) {
        if (!signal.aborted) Logger.withError(error).warn('coding_agent.t3.chat_header_checkout_failed');
        throw error;
      }
    } : skipToken,
  });
}

export function useThreadCheckout(
  api: T3MobilePort,
  pair: Pairing | null | undefined,
  threadId: string | undefined,
  checkoutId: string | undefined,
  enabled: boolean,
) {
  return useQuery(checkoutQuery(api, pair, threadId, checkoutId, enabled));
}

function sessionContextQuery(api: T3MobilePort, pair: Pairing | null | undefined, id: string, enabled: boolean) {
  return queryOptions({
    queryKey: ['coding-agent', 'session-context', queryIdentity(api), pair ? queryIdentity(pair) : null, id],
    queryFn: pair && enabled ? async ({ signal }) => {
      try {
        return await api.sessionContext(pair, id, signal);
      } catch (error) {
        if (!signal.aborted) Logger.withError(error).warn('coding_agent.t3.session_context_failed');
        throw error;
      }
    } : skipToken,
  });
}

export function useSessionContext(api: T3MobilePort, pair: Pairing | null | undefined, id: string, enabled: boolean) {
  return useQuery(sessionContextQuery(api, pair, id, enabled));
}

function resourceTabsQuery(
  api: WorkspaceTabsPort | undefined,
  pair: Pairing | null | undefined,
  checkoutId: string | undefined,
  enabled: boolean,
) {
  return queryOptions({
    queryKey: ['coding-agent', 'chat-resource-tabs', api ? queryIdentity(api) : null, pair ? queryIdentity(pair) : null, checkoutId],
    queryFn: api && pair && checkoutId && enabled ? async ({ signal }) => {
      try {
        const layout = await api.layout(pair, checkoutId);
        return layout.tabs;
      } catch (error) {
        if (!signal.aborted) Logger.withError(error).warn('coding_agent.chat_resource_tabs_failed');
        throw error;
      }
    } : skipToken,
  });
}

export function useChatResourceTabs(
  api: WorkspaceTabsPort | undefined,
  pair: Pairing | null | undefined,
  checkoutId: string | undefined,
  enabled: boolean,
) {
  return useQuery(resourceTabsQuery(api, pair, checkoutId, enabled));
}

function desktopAgentsQuery(api: T3MobilePort, pair: Pairing, enabled: boolean) {
  return queryOptions({
    queryKey: ['coding-agent', 'desktop-agents', queryIdentity(api), queryIdentity(pair)],
    queryFn: enabled ? async ({ signal }) => {
      try {
        return await api.agents(pair, signal);
      } catch (error) {
        if (!signal.aborted) Logger.withError(error).warn('coding_agent.t3.agents_list_failed');
        throw error;
      }
    } : skipToken,
  });
}

export function useDesktopAgents(api: T3MobilePort, pair: Pairing, enabled: boolean) {
  return useQuery(desktopAgentsQuery(api, pair, enabled));
}
