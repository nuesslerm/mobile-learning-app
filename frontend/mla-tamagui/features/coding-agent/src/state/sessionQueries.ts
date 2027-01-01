import { Logger } from '@lib/logging';
import { queryOptions, skipToken, useQuery } from '@tanstack/react-query';

import type { Pairing } from '../domain/mobile';
import { queryIdentity } from '../domain/queryIdentity';
import { useCodingAgent, type CodingAgent } from './useCases';

function checkoutQuery(
  run: CodingAgent['run'],
  pair: Pairing | null | undefined,
  threadId: string | undefined,
  checkoutId: string | undefined,
  enabled: boolean,
) {
  return queryOptions({
    queryKey: ['coding-agent', 'thread-checkout', pair ? queryIdentity(pair) : null, threadId, checkoutId],
    queryFn: pair && threadId && enabled ? async ({ signal }) => {
      try {
        return await run({ kind: 'LoadThreadCheckout', pair, threadId, checkoutId, signal });
      } catch (error) {
        if (!signal.aborted) Logger.withError(error).warn('coding_agent.t3.chat_header_checkout_failed');
        throw error;
      }
    } : skipToken,
  });
}

export function useThreadCheckout(
  pair: Pairing | null | undefined,
  threadId: string | undefined,
  checkoutId: string | undefined,
  enabled: boolean,
) {
  const { run } = useCodingAgent();
  return useQuery(checkoutQuery(run, pair, threadId, checkoutId, enabled));
}

function sessionContextQuery(run: CodingAgent['run'], pair: Pairing | null | undefined, id: string, enabled: boolean) {
  return queryOptions({
    queryKey: ['coding-agent', 'session-context', pair ? queryIdentity(pair) : null, id],
    queryFn: pair && enabled ? async ({ signal }) => {
      try {
        return await run({ kind: 'LoadSessionContext', pair, threadId: id, signal });
      } catch (error) {
        if (!signal.aborted) Logger.withError(error).warn('coding_agent.t3.session_context_failed');
        throw error;
      }
    } : skipToken,
  });
}

export function useSessionContext(pair: Pairing | null | undefined, id: string, enabled: boolean) {
  const { run } = useCodingAgent();
  return useQuery(sessionContextQuery(run, pair, id, enabled));
}

function resourceTabsQuery(
  { run, hasWorkspaceTabs }: CodingAgent,
  pair: Pairing | null | undefined,
  checkoutId: string | undefined,
  enabled: boolean,
) {
  return queryOptions({
    queryKey: ['coding-agent', 'chat-resource-tabs', pair ? queryIdentity(pair) : null, checkoutId],
    queryFn: hasWorkspaceTabs && pair && checkoutId && enabled ? async ({ signal }) => {
      try {
        const layout = await run({ kind: 'LoadTabs', pair, checkoutId });
        return layout.tabs;
      } catch (error) {
        if (!signal.aborted) Logger.withError(error).warn('coding_agent.chat_resource_tabs_failed');
        throw error;
      }
    } : skipToken,
  });
}

export function useChatResourceTabs(
  pair: Pairing | null | undefined,
  checkoutId: string | undefined,
  enabled: boolean,
) {
  return useQuery(resourceTabsQuery(useCodingAgent(), pair, checkoutId, enabled));
}

function desktopAgentsQuery(run: CodingAgent['run'], pair: Pairing, enabled: boolean) {
  return queryOptions({
    queryKey: ['coding-agent', 'desktop-agents', queryIdentity(pair)],
    queryFn: enabled ? async ({ signal }) => {
      try {
        return await run({ kind: 'ListAgents', pair, signal });
      } catch (error) {
        if (!signal.aborted) Logger.withError(error).warn('coding_agent.t3.agents_list_failed');
        throw error;
      }
    } : skipToken,
  });
}

export function useDesktopAgents(pair: Pairing, enabled: boolean) {
  const { run } = useCodingAgent();
  return useQuery(desktopAgentsQuery(run, pair, enabled));
}
