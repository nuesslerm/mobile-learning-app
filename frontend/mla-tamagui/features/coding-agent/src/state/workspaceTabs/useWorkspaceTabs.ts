import { Logger } from '@lib/logging';
import { queryOptions, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useCallback, useRef, useSyncExternalStore } from 'react';
import { AppState } from 'react-native';

import type { Pairing } from '../../domain/mobile';
import type { TabAction } from '../../domain/workspaceTabs/tabs';
import { queryIdentity } from '../../domain/queryIdentity';
import { useCodingAgent, type CodingAgent } from '../useCases';

function layoutQuery(run: CodingAgent['run'], pair: Pairing, checkout: string) {
  return queryOptions({
    queryKey: ['coding-agent', 'workspace-layout', queryIdentity(pair), checkout],
    queryFn: async ({ signal }) => {
      try {
        return await run({ kind: 'LoadTabs', pair, checkoutId: checkout });
      } catch (error) {
        if (!signal.aborted) Logger.withError(error).warn('coding_agent.workspace_tabs_failed');
        throw error;
      }
    },
  });
}

const foregroundSnapshot = () => AppState.currentState !== 'background' && AppState.currentState !== 'inactive';
const foregroundServerSnapshot = () => true;

export function useWorkspaceTabs(pair: Pairing, checkout: string) {
  const { run } = useCodingAgent();
  const client = useQueryClient();
  const options = layoutQuery(run, pair, checkout);
  const subscribe = useCallback((listener: () => void) => {
    const subscription = AppState.addEventListener('change', listener);
    return () => subscription.remove();
  }, []);
  const foreground = useSyncExternalStore(subscribe, foregroundSnapshot, foregroundServerSnapshot);
  const query = useQuery({ ...options, enabled: foreground });
  const mutation = useMutation({
    scope: { id: JSON.stringify(options.queryKey) },
    mutationFn: async (action: TabAction) => {
      try {
        return await run({ kind: 'ChangeTabs', pair, checkoutId: checkout, action });
      } catch (error) {
        Logger.withError(error).warn('coding_agent.workspace_tabs_failed');
        throw error;
      }
    },
    onMutate: () => client.cancelQueries({ queryKey: options.queryKey, exact: true }),
    onSuccess: (layout) => {
      client.setQueryData(options.queryKey, layout);
    },
  });
  const applying = useRef(false);
  const { mutateAsync, reset } = mutation;
  const { refetch } = query;
  /** Changes the tabs, or reads them again without an action. One change runs at a time. */
  const apply = useCallback(async (action?: TabAction) => {
    if (applying.current) return;
    if (!action) {
      reset();
      const next = await refetch();
      return next.isSuccess ? next.data : undefined;
    }
    applying.current = true;
    try {
      return await mutateAsync(action);
    } catch (error) {
      Logger.withError(error).debug('coding_agent.workspace_tabs_action_refused');
    } finally {
      applying.current = false;
    }
  }, [mutateAsync, refetch, reset]);

  return {
    layout: query.data,
    error: mutation.error ?? query.error ?? undefined,
    busy: query.isFetching || mutation.isPending,
    apply,
    foreground,
  };
}
