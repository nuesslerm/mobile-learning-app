import { useMemo } from 'react';

import { deriveDockStatus, type DockStatus } from '../domain/dockStatus';
import { useThreadShellStore } from './threadShellStore';

export function useDockStatus(): DockStatus {
  const threads = useThreadShellStore((state) => state.threads);
  return useMemo(() => deriveDockStatus(threads), [threads]);
}
