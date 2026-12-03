import { useState, useSyncExternalStore } from 'react';

import type { ChatImageViewerProps } from '../ports/ChatComponents';

/** What a viewer can do with its image, in the order it offers them, and what it says afterwards. */
export const IMAGE_ACTIONS = [
  { id: 'copy', label: 'Copy image', success: 'Image copied', failure: "Couldn't copy image" },
  { id: 'save', label: 'Save image', success: 'Image saved', failure: "Couldn't save image" },
  { id: 'share', label: 'Share…', success: '', failure: "Couldn't share image" },
] as const;

export type ImageAction = (typeof IMAGE_ACTIONS)[number];

const empty = { busy: false, message: '' };

function createImageActionFeedback() {
  let snapshot = empty;
  let timeout: ReturnType<typeof setTimeout> | undefined;
  const listeners = new Set<() => void>();

  function publish(next: typeof empty) {
    snapshot = next;
    listeners.forEach((listen) => listen());
  }

  return {
    subscribe(listen: () => void) {
      listeners.add(listen);
      return () => {
        listeners.delete(listen);
        if (!listeners.size) {
          clearTimeout(timeout);
          if (snapshot.message) snapshot = empty;
        }
      };
    },
    getSnapshot: () => snapshot,
    start() {
      if (snapshot.busy) return false;
      clearTimeout(timeout);
      publish({ busy: true, message: '' });
      return true;
    },
    finish(message: string) {
      const visibleMessage = listeners.size ? message : '';
      publish(visibleMessage ? { busy: false, message: visibleMessage } : empty);
      if (visibleMessage) timeout = setTimeout(() => publish(empty), 2400);
    },
  };
}

/** Runs one image action at a time, closes the menu it was picked from and keeps what to say about it for a moment. */
export function useImageActions(actions: ChatImageViewerProps['actions'], setOpen: (open: boolean) => void) {
  const [feedback] = useState(createImageActionFeedback);
  const { busy, message } = useSyncExternalStore(feedback.subscribe, feedback.getSnapshot, () => empty);
  return {
    busy,
    message,
    /** The actions this viewer was given, of the ones there are. */
    offered: IMAGE_ACTIONS.filter((row) => actions?.[row.id]),
    run(row: ImageAction) {
      const action = actions?.[row.id];
      if (!action || !feedback.start()) return;
      setOpen(false);
      void action().then(
        () => feedback.finish(row.success),
        () => feedback.finish(row.failure)
      );
    },
  };
}
