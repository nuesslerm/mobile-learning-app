import { useState } from 'react';

type Touch = { path: string; x: number; y: number };

function createNavigationTouchStore() {
  let touch: Touch | null = null;
  let until = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const listeners = new Set<() => void>();

  function publish(next: Touch | null) {
    if (touch === next) return;
    touch = next;
    for (const listener of listeners) listener();
  }

  function expire() {
    const remaining = until - performance.now();
    if (remaining > 0) timer = setTimeout(expire, remaining);
    else publish(null);
  }

  function arm(delay: number) {
    until = performance.now() + delay;
    clearTimeout(timer);
    timer = setTimeout(expire, delay);
  }

  function extend() {
    if (touch && performance.now() < until) arm(500);
  }

  return {
    subscribe(listener: () => void) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    getSnapshot: () => touch,
    extend,
    capture(path: string, x: number, y: number) {
      if (touch && touch.path !== path && performance.now() < until && Math.hypot(x - touch.x, y - touch.y) <= 30) {
        extend();
        return true;
      }
      const inLibrary = path === '/' || path.startsWith('/leetcode/');
      if (inLibrary) {
        arm(1000);
        publish({ path, x, y });
      } else {
        clearTimeout(timer);
        publish(null);
      }
      return false;
    },
  };
}

export type NavigationTouchStore = ReturnType<typeof createNavigationTouchStore>;

/** The last touch on the library, kept for as long as its screen change may take. */
export function useNavigationTouchStore(): NavigationTouchStore {
  const [store] = useState(createNavigationTouchStore);
  return store;
}
