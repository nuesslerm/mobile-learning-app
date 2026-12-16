import { create } from 'zustand';

import type { PageElement } from '../domain/workspaceTabs/pageContext';

type PageContextState = {
  element: PageElement | null;
  selectElement: (element: PageElement | null) => void;
  clear: () => void;
};

/** The element the phone tapped in the Browser tab, waiting to go with the next chat message. */
export const usePageContextStore = create<PageContextState>((set) => ({
  element: null,
  selectElement: (element) => set({ element }),
  clear: () => set({ element: null }),
}));

export const pageContext = {
  set: (element: PageElement | null) => usePageContextStore.getState().selectElement(element),
  clear: () => usePageContextStore.getState().clear(),
  get: () => usePageContextStore.getState().element,
} as const;
