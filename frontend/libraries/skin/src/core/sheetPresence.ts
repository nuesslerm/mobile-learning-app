import { createContext, useCallback, useContext, useRef } from 'react';

/** What the app does while any sheet is up, as taking the keyboard's rail away. */
export interface SheetPresence {
  open(): void;
  close(): void;
  /** A hook: whether any sheet is up now. */
  useAnyOpen(): boolean;
}

const SheetPresenceContext = createContext<SheetPresence | null>(null);
export const SheetPresenceProvider = SheetPresenceContext.Provider;

/** Tells the app a sheet is up for as long as `open` is true; a skin's sheet calls it. */
export function useAnnounceSheet() {
  const presence = useContext(SheetPresenceContext);
  const close = useRef<(() => void) | undefined>(undefined);
  return useCallback((surface: unknown) => {
    close.current?.();
    close.current = undefined;
    if (surface && presence) {
      presence.open();
      close.current = () => presence.close();
    }
  }, [presence]);
}

const none = () => false;

/** Whether any sheet is up, for a skin's part that must leave while one is (the keyboard's toolbar). False without a provider. */
export function useAnySheetOpen(): boolean {
  // the provider is mounted once at the root, so the hook it hands over is the same on every render
  const useAnyOpen = useContext(SheetPresenceContext)?.useAnyOpen ?? none;
  return useAnyOpen();
}
