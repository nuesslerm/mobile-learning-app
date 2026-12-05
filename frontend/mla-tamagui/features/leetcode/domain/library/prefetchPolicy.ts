export type PrefetchKind = 'description' | 'editor';

/**
 * Decides which routes are worth prefetching and which would be wasted work. A route is prefetched once until it is opened (asking again,
 * as every focus of a screen does, says no), and only a few editors wait unused at a time: each holds a web view, and a screen cannot
 * give a prefetched route back, so an editor over the cap is simply not prefetched.
 */
export function createPrefetchPolicy(options: { maxEditors: number }) {
  const waiting = new Set<string>();
  const key = (kind: PrefetchKind, id: string) => `${kind}:${id}`;
  const editorsWaiting = () => [...waiting].filter((entry) => entry.startsWith('editor:')).length;
  return {
    /** True when this route should be prefetched now. */
    take(kind: PrefetchKind, id: string): boolean {
      if (waiting.has(key(kind, id))) return false;
      if (kind === 'editor' && editorsWaiting() >= options.maxEditors) return false;
      waiting.add(key(kind, id));
      return true;
    },
    /** The route was opened: it is no longer waiting, so it may be prefetched again later and an editor slot is free. */
    opened(kind: PrefetchKind, id: string): void {
      waiting.delete(key(kind, id));
    },
    editorsWaiting,
  };
}
