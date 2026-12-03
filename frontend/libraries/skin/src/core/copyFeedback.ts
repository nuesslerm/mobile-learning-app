import { Logger } from '@lib/logging';
import { useState, useSyncExternalStore } from 'react';

type CopyStatus = 'copied' | 'failed' | undefined;

function createCopyFeedback() {
  let status: CopyStatus;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let latest = 0;
  const listeners = new Set<() => void>();

  function publish(next: CopyStatus) {
    status = next;
    listeners.forEach((listen) => listen());
  }

  return {
    subscribe(listen: () => void) {
      listeners.add(listen);
      return () => {
        listeners.delete(listen);
        if (!listeners.size) {
          latest += 1;
          clearTimeout(timer);
          status = undefined;
        }
      };
    },
    snapshot: () => status,
    async copy(write: () => Promise<boolean>, showFailed: boolean) {
      const attempt = ++latest;
      const copied = await write().catch((error) => {
        Logger.withError(error).warn('skin.copy_failed');
        return false;
      });
      if (attempt !== latest || !listeners.size || (!copied && !showFailed)) return;
      clearTimeout(timer);
      publish(copied ? 'copied' : 'failed');
      timer = setTimeout(() => publish(undefined), 1500);
    },
  };
}

export function useCopyFeedback(showFailed = false) {
  const [feedback] = useState(createCopyFeedback);
  const status = useSyncExternalStore(feedback.subscribe, feedback.snapshot, () => undefined);
  return { status, copy: (write: () => Promise<boolean>) => feedback.copy(write, showFailed) };
}
