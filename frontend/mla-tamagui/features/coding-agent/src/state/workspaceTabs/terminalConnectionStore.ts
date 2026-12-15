import { Logger } from '@lib/logging';

import type { Pairing } from '../../domain/mobile';
import type { TerminalConnection, WorkspaceLayout, WorkspaceTab, WorkspaceTabsPort } from '../../domain/workspaceTabs/tabs';

export type TerminalSnapshot = { output: string; snapshot: number; ready: boolean; error: string };
const EMPTY: TerminalSnapshot = { output: '', snapshot: 0, ready: false, error: '' };

export function createTerminalConnectionStore(
  api: Pick<WorkspaceTabsPort, 'terminal'>,
  pair: Pairing,
  layout: WorkspaceLayout,
  tab: WorkspaceTab,
  getSize: () => { cols: number; rows: number },
  previous: Pick<TerminalSnapshot, 'output' | 'snapshot'>,
) {
  let snapshot = { ...EMPTY, ...previous };
  let active: symbol | null = null;
  let connection: TerminalConnection | null = null;
  const listeners = new Set<() => void>();

  function publish(patch: Partial<TerminalSnapshot>) {
    const keys = Object.keys(patch) as (keyof TerminalSnapshot)[];
    if (keys.every((key) => snapshot[key] === patch[key])) return;
    snapshot = { ...snapshot, ...patch };
    for (const listener of listeners) listener();
  }

  function disconnect() {
    active = null;
    connection?.close();
    connection = null;
  }

  function connect() {
    const attempt = Symbol();
    active = attempt;
    publish({ ready: false, error: '' });
    void api.terminal(
      pair,
      layout,
      tab,
      (text, reset) => {
        if (active !== attempt) return;
        publish({
          ready: true,
          snapshot: reset ? snapshot.snapshot + 1 : snapshot.snapshot,
          output: ((reset ? '' : snapshot.output) + text).slice(-200000),
        });
      },
      (error) => { if (active === attempt) publish({ error, ready: false }); },
    ).then((opened) => {
      if (active !== attempt) {
        opened.close();
        return;
      }
      connection = opened;
      const { cols, rows } = getSize();
      connection.resize(cols, rows);
    }).catch((error) => {
      if (active === attempt) {
        Logger.withError(error).warn('coding_agent.terminal_connect_failed');
        publish({ error: error instanceof Error ? error.message : 'Could not connect to the terminal.' });
      }
    });
  }

  return {
    snapshot: () => snapshot,
    serverSnapshot: () => EMPTY,
    current: () => connection,
    subscribe(listener: () => void) {
      listeners.add(listener);
      if (listeners.size === 1) connect();
      return () => {
        listeners.delete(listener);
        if (listeners.size === 0) disconnect();
      };
    },
    reconnect() {
      disconnect();
      if (listeners.size > 0) connect();
    },
  };
}
