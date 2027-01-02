import { useOnUnmount } from '@lib/effects';
import { Logger } from '@lib/logging';
import { useCallback, useRef, useState } from 'react';

import type { CheckoutHistory, HistoryCursor } from '../domain/checkoutHistory';
import { useCodingAgent } from './useCases';
import type { Checkout } from './useCases/sourceControl';

/** The commits of a checkout, read page by page; one request at a time, and none before the list is opened. */
export function useCheckoutHistory({ pair, checkoutId }: Checkout) {
  const { run } = useCodingAgent();
  const request = useRef<AbortController | undefined>(undefined);
  const [history, setHistory] = useState<CheckoutHistory>();
  const [loading, setLoading] = useState(true);
  const [loadingMore, setLoadingMore] = useState(false);
  const [error, setError] = useState<string>();
  const load = useCallback(
    async (cursor: HistoryCursor | null) => {
      if (cursor && request.current) return;
      request.current?.abort();
      const controller = new AbortController();
      request.current = controller;
      setError(undefined);
      setLoading(!cursor);
      setLoadingMore(!!cursor);
      try {
        const { page, continues } = await run({ kind: 'LoadHistory', pair, checkoutId, cursor, signal: controller.signal });
        if (controller.signal.aborted) return;
        setHistory((prev) => (continues && prev?.head === page.head ? { ...page, commits: [...prev.commits, ...page.commits] } : page));
      } catch {
        if (controller.signal.aborted) return;
        Logger.warn('coding_agent.checkout_history_failed');
        setError('Could not load commits.');
      } finally {
        if (request.current === controller) {
          request.current = undefined;
          setLoading(false);
          setLoadingMore(false);
        }
      }
    },
    [run, pair, checkoutId]
  );
  function stop() {
    request.current?.abort();
    request.current = undefined;
  }
  useOnUnmount(stop);
  const next = history?.head && history.nextOffset !== null ? { head: history.head, offset: history.nextOffset } : null;
  return {
    history,
    loading,
    loadingMore,
    error,
    reload: () => void load(null),
    loadMore: next ? () => void load(next) : undefined,
    open() {
      if (!history && !request.current) void load(null);
    },
    forget() {
      stop();
      setHistory(undefined);
    },
  };
}
