import { ChatTextContext } from '@lib/skin';
import { useSyncExternalStore, type ReactNode } from 'react';
import { Dimensions, useWindowDimensions } from 'react-native';

import { useCodingAgent } from '../state/useCases';

export function ChatTextGate({ children }: { children: ReactNode }) {
  const { chatText: store } = useCodingAgent();
  const stored = useSyncExternalStore(
    store.subscribe,
    store.snapshot,
    () => null
  );
  useWindowDimensions();
  const screen = Dimensions.get('screen');
  const defaultSize = Math.min(screen.width, screen.height) >= 600 ? 16 : 14;
  return (
    <ChatTextContext.Provider
      value={{
        value: {
          size: stored?.size ?? defaultSize,
          font: stored?.font ?? 'system',
          lineSpacing: stored?.lineSpacing ?? 'default',
        },
        stored: stored !== null,
        defaultSize,
        update: (change) => store.save(change, defaultSize),
        reset: () => store.save(null, defaultSize),
      }}
    >
      {children}
    </ChatTextContext.Provider>
  );
}
