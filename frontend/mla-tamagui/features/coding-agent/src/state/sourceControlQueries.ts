import { Logger } from '@lib/logging';
import { queryOptions, skipToken, useQuery, useQueryClient } from '@tanstack/react-query';

import type { CheckoutChanges, CheckoutFileRequest } from '../domain/checkoutHistory';
import { RcaUnavailable, WorktreeMissing } from '../domain/t3Mobile';
import { queryIdentity } from '../domain/queryIdentity';
import { useCodingAgent, type CodingAgent } from './useCases';
import type { Checkout } from './useCases/sourceControl';

function checkoutQueryKey({ pair, checkoutId }: Checkout) {
  return ['coding-agent', 'source-control', queryIdentity(pair), checkoutId] as const;
}

function checkoutChangesQuery(run: CodingAgent['run'], checkout: Checkout, enabled: boolean) {
  return queryOptions({
    queryKey: [...checkoutQueryKey(checkout), 'changes'],
    queryFn: enabled ? async ({ signal }) => {
      try {
        return await run({ kind: 'LoadChanges', ...checkout, signal });
      } catch (error) {
        if (!signal.aborted) Logger.withError(error).warn('coding_agent.checkout_comparison_failed');
        throw error;
      }
    } : skipToken,
  });
}

export function useCheckoutChanges(checkout: Checkout, enabled: boolean) {
  const { run } = useCodingAgent();
  const options = checkoutChangesQuery(run, checkout, enabled);
  const client = useQueryClient();
  const result = useQuery(options);
  return {
    result,
    remember: (changes: CheckoutChanges) => client.setQueryData(options.queryKey, changes),
  };
}

function checkoutCommitQuery(run: CodingAgent['run'], checkout: Checkout, sha: string | undefined) {
  return queryOptions({
    queryKey: [...checkoutQueryKey(checkout), 'commit', sha],
    queryFn: sha ? async ({ signal }) => {
      try {
        return await run({ kind: 'LoadCommit', ...checkout, sha, signal });
      } catch (error) {
        if (!signal.aborted) Logger.withError(error).warn('coding_agent.checkout_comparison_failed');
        throw error;
      }
    } : skipToken,
  });
}

export function useCheckoutCommit(checkout: Checkout, sha: string | undefined) {
  const { run } = useCodingAgent();
  return useQuery(checkoutCommitQuery(run, checkout, sha));
}

function checkoutFileQuery(run: CodingAgent['run'], checkout: Checkout, file: CheckoutFileRequest | undefined) {
  return queryOptions({
    queryKey: [...checkoutQueryKey(checkout), 'file', file],
    queryFn: file ? async ({ signal }) => {
      try {
        return await run({ kind: 'LoadFileDiff', ...checkout, file, signal });
      } catch (error) {
        if (!signal.aborted) Logger.withError(error).warn('coding_agent.checkout_file_failed');
        throw error;
      }
    } : skipToken,
  });
}

export function useCheckoutFile(checkout: Checkout, file: CheckoutFileRequest | undefined) {
  const { run } = useCodingAgent();
  return useQuery(checkoutFileQuery(run, checkout, file));
}

function checkoutPullRequestQuery(run: CodingAgent['run'], checkout: Checkout, enabled: boolean) {
  return queryOptions({
    queryKey: [...checkoutQueryKey(checkout), 'pull-request'],
    queryFn: enabled ? async ({ signal }) => {
      try {
        return await run({ kind: 'LoadPullRequest', ...checkout, signal });
      } catch (error) {
        if (!signal.aborted) Logger.withError(error).warn('coding_agent.checkout_pull_request_failed');
        throw error;
      }
    } : skipToken,
  });
}

export function useCheckoutPullRequest(checkout: Checkout, enabled: boolean) {
  const { run } = useCodingAgent();
  return useQuery(checkoutPullRequestQuery(run, checkout, enabled));
}

function chatCheckoutQuery(run: CodingAgent['run'], thread?: string, checkoutId?: string) {
  return queryOptions({
    queryKey: ['coding-agent', 'chat-checkout', thread, checkoutId],
    queryFn: thread || checkoutId ? async ({ signal }) => {
      try {
        return await run({ kind: 'FindCheckout', threadId: thread, checkoutId, signal });
      } catch (error) {
        if (!signal.aborted) Logger.withError(error).warn('coding_agent.t3.thread_checkout_failed');
        throw error;
      }
    } : skipToken,
  });
}

export function useChatCheckout(thread?: string, checkoutId?: string) {
  const { run } = useCodingAgent();
  const query = useQuery(chatCheckoutQuery(run, thread, checkoutId));
  const error = !thread && !checkoutId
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
