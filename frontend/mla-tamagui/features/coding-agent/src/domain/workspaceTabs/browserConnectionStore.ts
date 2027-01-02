import { Logger } from '@lib/logging';

import { PageElement } from './pageContext';
import type { BrowserConnection, BrowserEvents } from './tabs';

type BrowserSnapshot = { uri: string; url: string; back: boolean; forward: boolean; error: string };
type BrowserSize = { width: number; height: number; mobile: boolean };
const EMPTY: BrowserSnapshot = { uri: '', url: '', back: false, forward: false, error: '' };

export type BrowserTarget = {
  open(events: BrowserEvents): Promise<BrowserConnection>;
  /** A text field of the page took or lost the focus; absent where the page has its own keyboard. */
  onTextFocus?: (editable: boolean) => void;
  pickImage?: () => Promise<string | null>;
  onElement(element: PageElement): void;
};

/** One browser of the desktop: attached while someone listens, and attached again only when asked. */
export function createBrowserConnectionStore({ open, onTextFocus, pickImage, onElement }: BrowserTarget, getSize: () => BrowserSize) {
  let snapshot = EMPTY;
  let active: symbol | null = null;
  let connection: BrowserConnection | null = null;
  const listeners = new Set<() => void>();

  function publish(patch: Partial<BrowserSnapshot>) {
    const keys = Object.keys(patch) as (keyof BrowserSnapshot)[];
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
    publish({ uri: '', error: '' });
    void open({
      onFrame: (uri) => { if (active === attempt) publish({ uri }); },
      onError: (error) => { if (active === attempt) publish({ error }); },
      onNavigation: (url, back, forward) => { if (active === attempt) publish({ url, back, forward }); },
      onTextFocus: onTextFocus && ((editable) => { if (active === attempt) onTextFocus(editable); }),
      pickImage,
      onElement: (picked) => {
        const parsed = PageElement.safeParse(picked);
        if (active === attempt && parsed.success) onElement(parsed.data);
      },
    }).then((opened) => {
      if (active !== attempt) {
        opened.close();
        return;
      }
      connection = opened;
      const { width, height, mobile } = getSize();
      connection.resize(width, height, mobile);
    }).catch((error) => {
      if (active === attempt) {
        Logger.withError(error).warn('coding_agent.browser_connect_failed');
        publish({ error: error instanceof Error ? error.message : 'Could not connect to the browser.' });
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
