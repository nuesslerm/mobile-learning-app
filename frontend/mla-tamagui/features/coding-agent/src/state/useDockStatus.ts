import { useMemo } from 'react';

import { deriveDockStatus, withChatActivity, type DockStatus } from '../domain/dockStatus';
import { useChatActivity } from './dockActivity';
import { useThreadShellStore } from './threadShellStore';

export function useDockStatus(): DockStatus {
  const threads = useThreadShellStore((state) => state.threads);
  const chats = useChatActivity();
  return useMemo(() => withChatActivity(deriveDockStatus(threads), [...chats.values()]), [threads, chats]);
}
