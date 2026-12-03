import { Logger } from '@lib/logging';
import { queryOptions, skipToken, useQuery } from '@tanstack/react-query';

import type { CodingAgentPorts } from '../domain/ports';
import type { T3Attachment, T3Conversation, T3ImageSource } from '../domain/t3Mobile';
import { queryIdentity } from './queryIdentity';

const EXPIRES_LEAD_MS = 30_000;

function imageQuery(session: T3Conversation | undefined, attachment: T3Attachment) {
  return queryOptions({
    queryKey: ['coding-agent', 'chat-image', session ? queryIdentity(session) : null, attachment.id, attachment.name, attachment.mimeType],
    queryFn: session ? async ({ signal }) => {
      try {
        return await session.resolveImage(attachment);
      } catch (error) {
        if (!signal.aborted) Logger.withError(error).warn('coding_agent.chat.image_unavailable');
        throw error;
      }
    } : skipToken,
    refetchInterval: ({ state }) => state.data && state.status !== 'error'
      ? Math.max(1000, state.data.expiresAt - Date.now() - EXPIRES_LEAD_MS)
      : false,
    refetchIntervalInBackground: true,
  });
}

function imageActionsQuery(
  resolve: CodingAgentPorts['imageActionsFor'],
  attachment: T3Attachment,
  source: T3ImageSource | undefined,
) {
  return queryOptions({
    queryKey: ['coding-agent', 'chat-image-actions', source ? queryIdentity(source) : null, attachment.name, attachment.mimeType],
    queryFn: source ? async ({ signal }) => {
      try {
        return await resolve({ uri: source.uri, name: attachment.name, mimeType: attachment.mimeType }, signal);
      } catch (error) {
        if (!signal.aborted) Logger.withError(error).warn('coding_agent.chat.image_actions_unavailable');
        throw error;
      }
    } : skipToken,
    gcTime: 0,
    staleTime: Infinity,
  });
}

export function useT3Image(
  resolve: CodingAgentPorts['imageActionsFor'],
  session: T3Conversation | undefined,
  attachment: T3Attachment,
  viewing: boolean,
) {
  const source = useQuery(imageQuery(session, attachment));
  const actions = useQuery(imageActionsQuery(resolve, attachment, viewing ? source.data : undefined));
  return { source: source.data, failed: source.isError, actions: actions.data };
}
