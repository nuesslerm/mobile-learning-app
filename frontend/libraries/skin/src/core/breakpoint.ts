import { useSyncExternalStore } from 'react';
import { Dimensions } from 'react-native';

import { breakpointOf, type Breakpoint } from './breakpoints';

function subscribe(onChange: () => void): () => void {
  const subscription = Dimensions.addEventListener('change', onChange);
  return () => subscription.remove();
}

const current = (): Breakpoint => breakpointOf(Dimensions.get('window').width);
// a static web export renders with no window: the phone layout, then the real one once the page hydrates
const server = (): Breakpoint => 'compact';

/** The window's size class, updated when the window is resized or the device turns. */
export function useBreakpoint(): Breakpoint {
  return useSyncExternalStore(subscribe, current, server);
}
