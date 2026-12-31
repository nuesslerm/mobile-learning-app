import { useState } from 'react';
import { Animated, Platform } from 'react-native';
import { useLifetime, useOnUnmount } from '@lib/effects';
import { useReducedMotion } from '@lib/skin/ui';

const useNativeDriver = Platform.OS !== 'web';

/** The controls dim two seconds after the last touch, and the explanation slides in and out. */
export function useControlMotion() {
  const reduced = useReducedMotion();
  const [opacity] = useState(() => new Animated.Value(1));
  const [reveal] = useState(() => new Animated.Value(0));
  function hold() {
    opacity.stopAnimation();
    opacity.setValue(1);
  }
  function brighten() {
    hold();
    Animated.timing(opacity, {
      toValue: 0.1,
      delay: 2000,
      duration: reduced ? 0 : 200,
      useNativeDriver,
      isInteraction: false,
    }).start();
  }
  function slide(from: 1 | -1) {
    reveal.setValue(from);
    Animated.timing(reveal, { toValue: 0, duration: reduced ? 0 : 160, useNativeDriver }).start();
  }
  useLifetime(() => {
    brighten();
  });
  useOnUnmount(() => {
    opacity.stopAnimation();
    reveal.stopAnimation();
  });
  const pane = {
    opacity: reveal.interpolate({ inputRange: [-1, 0, 1], outputRange: [0.2, 1, 0.2] }),
    transform: [{ translateX: Animated.multiply(reveal, -18) }],
  };
  return { opacity, hold, brighten, slide, pane };
}
