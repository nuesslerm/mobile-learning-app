type Counts = { listeners: number; intervals: number };

export type LeakProbe = {
  /** Event listeners and intervals added since `start` and not yet removed. */
  outstanding(): Counts;
  stop(): void;
};

type Target = Pick<EventTarget, 'addEventListener' | 'removeEventListener'>;

const key = (type: string, listener: unknown, capture: unknown): string =>
  `${type}|${capture === true || (typeof capture === 'object' && capture !== null && (capture as { capture?: boolean }).capture === true)}`
  + `|${String(listener)}`;

/** Counts what a mount leaves behind on window, document and the timer globals, so a test can compare mount-unmount cycles. */
export function startLeakProbe(): LeakProbe {
  const live = new Map<Target, Map<unknown, Set<string>>>();
  const restores: (() => void)[] = [];
  let intervals = 0;

  for (const target of [window, document] as Target[]) {
    const add = target.addEventListener.bind(target);
    const remove = target.removeEventListener.bind(target);
    const byListener = new Map<unknown, Set<string>>();
    live.set(target, byListener);
    target.addEventListener = ((type: string, listener: unknown, options?: unknown) => {
      if (listener) {
        const keys = byListener.get(listener) ?? new Set<string>();
        keys.add(key(type, '', options));
        byListener.set(listener, keys);
      }
      return add(type, listener as EventListener, options as AddEventListenerOptions);
    }) as Target['addEventListener'];
    target.removeEventListener = ((type: string, listener: unknown, options?: unknown) => {
      byListener.get(listener)?.delete(key(type, '', options));
      return remove(type, listener as EventListener, options as EventListenerOptions);
    }) as Target['removeEventListener'];
    restores.push(() => {
      target.addEventListener = add as Target['addEventListener'];
      target.removeEventListener = remove as Target['removeEventListener'];
    });
  }

  const setI = window.setInterval;
  const clearI = window.clearInterval;
  const active = new Set<unknown>();
  window.setInterval = ((...args: Parameters<typeof setInterval>) => {
    const id = setI(...args);
    active.add(id);
    intervals += 1;
    return id;
  }) as typeof setInterval;
  window.clearInterval = ((id?: Parameters<typeof clearInterval>[0]) => {
    if (active.delete(id)) intervals -= 1;
    return clearI(id);
  }) as typeof clearInterval;
  restores.push(() => {
    window.setInterval = setI;
    window.clearInterval = clearI;
  });

  return {
    outstanding: () => ({
      listeners: [...live.values()].reduce((sum, byListener) => sum + [...byListener.values()].reduce((n, keys) => n + keys.size, 0), 0),
      intervals,
    }),
    stop: () => restores.forEach((restore) => restore()),
  };
}
