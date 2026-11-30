import { createContext, useContext, useEffect } from 'react';

/** What the app does while any sheet is up, as taking the keyboard's rail away. */
export interface SheetPresence {
  open(): void;
  close(): void;
}

const SheetPresenceContext = createContext<SheetPresence | null>(null);
export const SheetPresenceProvider = SheetPresenceContext.Provider;

/** Tells the app a sheet is up for as long as `open` is true; a skin's sheet calls it. */
export function useAnnounceSheet(open: boolean): void {
  const presence = useContext(SheetPresenceContext);
  useEffect(() => {
    if (!open || !presence) return;
    presence.open();
    return () => presence.close();
  }, [open, presence]);
}
