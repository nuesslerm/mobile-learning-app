import { Logger } from '@lib/logging';
import type { ChatTextPreference } from '@lib/skin';

/** How a chat's text looks: read once, then changed at once on screen and kept one write at a time. */
export function createChatTextStore({ load: read, save: write }: {
  load: () => Promise<Partial<ChatTextPreference> | null>;
  save: (chatText: ChatTextPreference | null) => Promise<void>;
}) {
  let snapshot: Partial<ChatTextPreference> | null = null;
  const listeners = new Set<() => void>();
  let hydration: Promise<void> | undefined;
  let pending = Promise.resolve();
  let revision = 0;
  function publish(next: typeof snapshot) {
    snapshot = next;
    listeners.forEach((listener) => listener());
  }
  function load() {
    return (hydration ??= read()
      .then(publish)
      .catch((cause) => {
        Logger.withError(cause).warn(
          'coding-agent.settings.load_chat_text_failed'
        );
      }));
  }
  function save(
    change: Partial<ChatTextPreference> | null,
    defaultSize: number
  ) {
    void load().then(() => {
      const next = change && {
        size: snapshot?.size ?? defaultSize,
        font: snapshot?.font ?? 'system',
        lineSpacing: snapshot?.lineSpacing ?? 'default',
        ...change,
      };
      if (
        snapshot?.size === next?.size &&
        snapshot?.font === next?.font &&
        snapshot?.lineSpacing === next?.lineSpacing &&
        Boolean(snapshot) === Boolean(next)
      )
        return;
      const version = ++revision;
      publish(next);
      pending = pending
        .then(() => write(next))
        .catch(async (cause) => {
          Logger.withError(cause).warn(
            'coding-agent.settings.save_chat_text_failed'
          );
          if (revision === version) {
            try {
              const saved = await read();
              if (revision === version) publish(saved);
            } catch (readError) {
              Logger.withError(readError).warn(
                'coding-agent.settings.load_chat_text_failed'
              );
            }
          }
        });
    });
  }
  return {
    save,
    snapshot: () => snapshot,
    subscribe(listener: () => void) {
      listeners.add(listener);
      void load();
      return () => {
        listeners.delete(listener);
      };
    },
  };
}

export type ChatTextStore = ReturnType<typeof createChatTextStore>;
