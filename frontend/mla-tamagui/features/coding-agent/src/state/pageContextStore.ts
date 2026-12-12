import { useSyncExternalStore } from 'react';

import type { PageElement } from '../domain/workspaceTabs/pageContext';

let element: PageElement | null = null;
const listeners = new Set<() => void>();
const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => void listeners.delete(listener);
};

/** The element the phone tapped in the Browser tab, waiting to go with the next chat message. */
export const pageContext = {
  set(next: PageElement | null) {
    element = next;
    listeners.forEach((listener) => listener());
  },
  clear: () => pageContext.set(null),
  get: () => element,
};

export function usePageContext(): PageElement | null {
  return useSyncExternalStore(subscribe, pageContext.get, pageContext.get);
}
