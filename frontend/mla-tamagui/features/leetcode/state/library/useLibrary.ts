import { useSyncExternalStore } from 'react';

import { useLeetCode } from '../useCases';

export function useLibrary() {
  const { library } = useLeetCode();
  return { ...useSyncExternalStore(library.subscribe, library.snapshot, library.snapshot), actions: library };
}
