import { useSyncExternalStore } from 'react';

const never = () => () => undefined;

/** False while a statically exported page is being hydrated; true on every later render and on a client-only mount. */
export function useHydrated(): boolean {
  return useSyncExternalStore(never, () => true, () => false);
}
