import { Logger } from '@lib/logging';

type ObservedRoute = { pathname: string; unmatched: boolean };

export function observeRouteChanges(
  readRoute: () => ObservedRoute | undefined,
  subscribe: (listener: () => void) => () => void,
  onInitialPath: (pathname: string) => void,
  onChange?: (to: string, from: string | undefined) => void,
): () => void {
  let previous: ObservedRoute | undefined;
  function report() {
    const route = readRoute();
    if (!route) return;
    const { pathname, unmatched } = route;
    if (pathname !== previous?.pathname) {
      Logger.info('route.change', { to: pathname, from: previous?.pathname });
      onChange?.(pathname, previous?.pathname);
    }
    if (unmatched && (pathname !== previous?.pathname || !previous?.unmatched)) {
      Logger.warn('nav.unmatched', { pathname });
    }
    const first = previous === undefined;
    previous = route;
    if (first) onInitialPath(pathname);
  }

  const unsubscribe = subscribe(report);
  report();
  return unsubscribe;
}
