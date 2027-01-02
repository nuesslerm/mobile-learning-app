import { useOnUnmount } from '@lib/effects';
import { Logger } from '@lib/logging';
import { useRef, useState } from 'react';

import type { Pairing } from '../domain/mobile';
import { RcaUnavailable, WorktreeMissing } from '../domain/t3Mobile';
import { chatRoute, workspaceTabRoute, type CheckoutRow, type CheckoutSessions } from '../domain/workspaceCatalog';
import { useAgentNav } from './agentNav';
import { useCodingAgent } from './useCases';

/** Opening a workspace: straight into its active tab or chat, or its list of chats when none is active. */
export function useCheckoutOpening(pair: Pairing) {
  const nav = useAgentNav();
  const { run, hasWorkspaceTabs } = useCodingAgent();
  const [selected, setSelected] = useState<CheckoutRow>();
  const [sessions, setSessions] = useState<CheckoutSessions>();
  const [error, setError] = useState('');
  const [availability, setAvailability] = useState<'missing' | 'offline'>();
  const request = useRef<AbortController | undefined>(undefined);
  const stop = () => request.current?.abort();
  useOnUnmount(stop);

  /** Where the workspace is to be left for, undefined to stay with its chats. */
  async function destination(row: CheckoutRow, found: CheckoutSessions) {
    const tabs = hasWorkspaceTabs && await run({ kind: 'LoadTabs', pair, checkoutId: row.id });
    if (tabs && (tabs.active || !found.sessions.length)) return workspaceTabRoute(row.id, row.name);
    return found.active ? chatRoute(found.active, row.name, row.id) : undefined;
  }
  function fail(cause: unknown) {
    const known = cause instanceof WorktreeMissing || cause instanceof RcaUnavailable;
    if (known) setAvailability(cause instanceof WorktreeMissing ? 'missing' : 'offline');
    setError(known ? cause.message : 'Could not load workspace chats.');
  }
  async function open(row: CheckoutRow) {
    request.current?.abort();
    const { signal } = (request.current = new AbortController());
    setSelected(row);
    setAvailability(row.missing ? 'missing' : undefined);
    setSessions(undefined);
    setError('');
    if (row.missing) return;
    try {
      const found = await run({ kind: 'ListSessions', pair, checkoutId: row.id, signal });
      if (signal.aborted) return;
      const route = await destination(row, found);
      if (signal.aborted) return;
      if (!route) {
        setSessions(found);
        return;
      }
      setSelected(undefined);
      nav.push(route);
    } catch (cause) {
      if (signal.aborted) return;
      Logger.warn('coding_agent.t3.checkout_open_failed');
      fail(cause);
    }
  }
  return {
    selected,
    sessions: sessions?.sessions,
    error,
    availability,
    open: (row: CheckoutRow) => void open(row),
    close() {
      stop();
      setSelected(undefined);
    },
  };
}
