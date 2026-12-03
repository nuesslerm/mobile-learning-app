import { useSyncExternalStore } from 'react';

import { useKeyboardStore } from '../core/keyboardStore';
import type { KeyboardFrame } from '../ports/KeyboardFrame';
import { startKeyboardSource } from './keyboardSource';

let subscribers = 0;
let stopSource: (() => void) | undefined;

function subscribe(listener: () => void) {
  const unsubscribe = useKeyboardStore.subscribe(listener);
  subscribers += 1;
  if (subscribers === 1) stopSource = startKeyboardSource();

  return () => {
    unsubscribe();
    subscribers -= 1;
    if (subscribers === 0) {
      stopSource?.();
      stopSource = undefined;
      useKeyboardStore.getState().setKeyboardHidden();
    }
  };
}

export function useKeyboardFrame(): KeyboardFrame {
  const { visible, height, duration, easing } = useSyncExternalStore(
    subscribe,
    useKeyboardStore.getState,
    useKeyboardStore.getInitialState,
  );
  return { visible, height, duration, easing };
}
