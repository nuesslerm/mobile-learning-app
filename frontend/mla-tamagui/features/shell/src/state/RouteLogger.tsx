import { Logger } from '@lib/logging';

export function observeRouteChanges(
  readPath: () => string | undefined,
  subscribe: (listener: () => void) => () => void,
): () => void {
  let previous: string | undefined;
  function report() {
    const path = readPath();
    if (path === undefined || path === previous) return;
    Logger.info('route.change', { to: path, from: previous });
    previous = path;
  }

  const unsubscribe = subscribe(report);
  report();
  return unsubscribe;
}
