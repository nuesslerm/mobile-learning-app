import { Logger } from '@lib/logging';
import { queryOptions, skipToken, useQuery, useQueryClient } from '@tanstack/react-query';

import type { CheckoutChanges } from '../domain/checkoutHistory';
import type { Pairing } from '../domain/mobile';
import { RcaUnavailable, WorktreeMissing, type T3MobilePort } from '../domain/t3Mobile';
import { queryIdentity } from '../domain/queryIdentity';

export type Checkout = {
  api: T3MobilePort;
  pair: Pairing;
  checkoutId: string;
};

function checkoutQueryKey({ api, pair, checkoutId }: Checkout) {
  return ['coding-agent', 'source-control', queryIdentity(api), queryIdentity(pair), checkoutId] as const;
}

function checkoutChangesQuery(checkout: Checkout, enabled: boolean) {
  return queryOptions({
    queryKey: [...checkoutQueryKey(checkout), 'changes'],
    queryFn: enabled ? async ({ signal }) => {
      try {
        return await checkout.api.checkoutChanges(checkout.pair, checkout.checkoutId, signal);
      } catch (error) {
        if (!signal.aborted) Logger.withError(error).warn('coding_agent.checkout_comparison_failed');
        throw error;
      }
    } : skipToken,
  });
}

export function useCheckoutChanges(checkout: Checkout, enabled: boolean) {
  const options = checkoutChangesQuery(checkout, enabled);
  const client = useQueryClient();
  const result = useQuery(options);
  return {
    result,
    remember: (changes: CheckoutChanges) => client.setQueryData(options.queryKey, changes),
  };
}

function checkoutCommitQuery(checkout: Checkout, sha: string | undefined) {
  return queryOptions({
    queryKey: [...checkoutQueryKey(checkout), 'commit', sha],
    queryFn: sha ? async ({ signal }) => {
      try {
        return await checkout.api.checkoutCommit(checkout.pair, checkout.checkoutId, sha, signal);
      } catch (error) {
        if (!signal.aborted) Logger.withError(error).warn('coding_agent.checkout_comparison_failed');
        throw error;
      }
    } : skipToken,
  });
}

export function useCheckoutCommit(checkout: Checkout, sha: string | undefined) {
  return useQuery(checkoutCommitQuery(checkout, sha));
}

type DiffRequest = { head: string; base?: string; path: string; oldPath?: string };

function checkoutFileQuery(checkout: Checkout, file: DiffRequest | undefined) {
  return queryOptions({
    queryKey: [...checkoutQueryKey(checkout), 'file', file],
    queryFn: file ? async ({ signal }) => {
      try {
        return await checkout.api.checkoutFile(checkout.pair, checkout.checkoutId, file, signal);
      } catch (error) {
        if (!signal.aborted) Logger.withError(error).warn('coding_agent.checkout_file_failed');
        throw error;
      }
    } : skipToken,
  });
}

export function useCheckoutFile(checkout: Checkout, file: DiffRequest | undefined) {
  return useQuery(checkoutFileQuery(checkout, file));
}

function checkoutPullRequestQuery(checkout: Checkout, enabled: boolean) {
  return queryOptions({
    queryKey: [...checkoutQueryKey(checkout), 'pull-request'],
    queryFn: enabled ? async ({ signal }) => {
      try {
        return await checkout.api.checkoutPullRequest(checkout.pair, checkout.checkoutId, signal);
      } catch (error) {
        if (!signal.aborted) Logger.withError(error).warn('coding_agent.checkout_pull_request_failed');
        throw error;
      }
    } : skipToken,
  });
}

export function useCheckoutPullRequest(checkout: Checkout, enabled: boolean) {
  return useQuery(checkoutPullRequestQuery(checkout, enabled));
}

function chatCheckoutQuery(api: T3MobilePort | undefined, thread?: string, checkoutId?: string) {
  return queryOptions({
    queryKey: ['coding-agent', 'chat-checkout', api ? queryIdentity(api) : null, thread, checkoutId],
    queryFn: api && (thread || checkoutId) ? async ({ signal }) => {
      try {
        const pair = await api.restore();
        if (signal.aborted) throw new Error('Checkout lookup canceled.');
        if (!pair) return { state: 'unpaired' as const };
        const row = thread
          ? await api.threadCheckout(pair, thread, checkoutId, signal)
          : (await api.workspaces(pair, signal)).checkouts.find((item) => item.id === checkoutId);
        if (!row || row.missing) throw new WorktreeMissing();
        return { state: 'ready' as const, pair, row };
      } catch (error) {
        if (!signal.aborted) Logger.withError(error).warn('coding_agent.t3.thread_checkout_failed');
        throw error;
      }
    } : skipToken,
  });
}

export function useChatCheckout(api: T3MobilePort | undefined, thread?: string, checkoutId?: string) {
  const query = useQuery(chatCheckoutQuery(api, thread, checkoutId));
  const error = !api || (!thread && !checkoutId)
    ? 'Open Source Control from a chat.'
    : query.data?.state === 'unpaired'
      ? 'Pair a desktop to open Source Control.'
      : query.isError
        ? query.error instanceof WorktreeMissing || query.error instanceof RcaUnavailable
          ? query.error.message
          : 'Could not load this chat’s checkout.'
        : '';
  return { target: query.data?.state === 'ready' ? query.data : undefined, error, reload: query.refetch };
}
