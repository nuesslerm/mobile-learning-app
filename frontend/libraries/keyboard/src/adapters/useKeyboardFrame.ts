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

function frame({ visible, height, duration, easing }: KeyboardFrame): KeyboardFrame {
  return { visible, height, duration, easing };
}

const initialFrame = frame(useKeyboardStore.getInitialState());
let lastFrame = initialFrame;

function getFrame(): KeyboardFrame {
  const state = useKeyboardStore.getState();
  if (state.visible !== lastFrame.visible || state.height !== lastFrame.height ||
      state.duration !== lastFrame.duration || state.easing !== lastFrame.easing) {
    lastFrame = frame(state);
  }
  return lastFrame;
}

export function useKeyboardFrame(): KeyboardFrame {
  return useSyncExternalStore(subscribe, getFrame, () => initialFrame);
}
