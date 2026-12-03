import { useEffect, useRef } from 'react';

/**
 * Gives a resource back when the component leaves the tree: `release` runs once, then, in the form it had on the last
 * render. Approved by the owner on 3 Dec 2026 (issue 119, decision 13) for a resource no user action releases.
 */
export function useOnUnmount(release: () => void): void {
  const latest = useRef(release);
  latest.current = release;
  useEffect(() => () => latest.current(), []);
}
