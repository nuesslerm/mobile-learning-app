import { useMemo } from 'react';

import { deriveDockStatus, withWorkingChats, type DockStatus } from '../domain/dockStatus';
import { useChatsWorking } from './dockActivity';
import { useThreadShellStore } from './threadShellStore';

export function useDockStatus(): DockStatus {
  const threads = useThreadShellStore((state) => state.threads);
  const chats = useChatsWorking();
  return useMemo(() => withWorkingChats(deriveDockStatus(threads), [...chats.values()]), [threads, chats]);
}
