import type { Handler, Message } from '@lib/use-case';

import type { Pairing } from '../../domain/mobile';
import type { CodingAgentPorts } from '../../domain/ports';
import { WorktreeMissing, type SessionContext } from '../../domain/t3Mobile';
import type { CheckoutRow, CheckoutSessions } from '../../domain/workspaceCatalog';

type Desktop = Pick<CodingAgentPorts, 't3Mobile'>;

/** The chats of a workspace, and which one it has open. */
export type ListSessions = Message<'ListSessions', Promise<CheckoutSessions>> & { pair: Pairing; checkoutId: string; signal: AbortSignal };
export const listSessionsHandler: Handler<ListSessions, Desktop> = ({ pair, checkoutId, signal }, { t3Mobile }) => t3Mobile.checkoutSessions(pair, checkoutId, signal);

/** The workspace a chat runs in and the chats beside it. */
export type LoadSessionContext = Message<'LoadSessionContext', Promise<SessionContext>> & { pair: Pairing; threadId: string; signal: AbortSignal };
export const loadSessionContextHandler: Handler<LoadSessionContext, Desktop> = ({ pair, threadId, signal }, { t3Mobile }) => t3Mobile.sessionContext(pair, threadId, signal);

export type LoadThreadCheckout = Message<'LoadThreadCheckout', Promise<CheckoutRow>> & { pair: Pairing; threadId: string; checkoutId: string | undefined; signal: AbortSignal };
export const loadThreadCheckoutHandler: Handler<LoadThreadCheckout, Desktop> = ({ pair, threadId, checkoutId, signal }, { t3Mobile }) =>
  t3Mobile.threadCheckout(pair, threadId, checkoutId, signal);

export type ChatCheckout = { state: 'unpaired' } | { state: 'ready'; pair: Pairing; row: CheckoutRow };

/** The checkout behind a chat or a workspace, on the desktop this phone was paired with. */
export type FindCheckout = Message<'FindCheckout', Promise<ChatCheckout>> & { threadId: string | undefined; checkoutId: string | undefined; signal: AbortSignal };
export const findCheckoutHandler: Handler<FindCheckout, Desktop> = async ({ threadId, checkoutId, signal }, { t3Mobile }) => {
  const pair = await t3Mobile.restore();
  if (signal.aborted) throw new Error('Checkout lookup canceled.');
  if (!pair) return { state: 'unpaired' };
  const row = threadId
    ? await t3Mobile.threadCheckout(pair, threadId, checkoutId, signal)
    : (await t3Mobile.workspaces(pair, signal)).checkouts.find((item) => item.id === checkoutId);
  if (!row || row.missing) throw new WorktreeMissing();
  return { state: 'ready', pair, row };
};
