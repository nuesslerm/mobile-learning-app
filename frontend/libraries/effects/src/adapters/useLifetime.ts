import { useEffect } from 'react';

/**
 * Owns a resource for as long as the component is in the tree: `setup` runs once when it appears and returns what gives
 * the resource back when it leaves. It never runs again for a changed prop: a resource that follows state is not a
 * lifetime. Approved by the owner on 3 Dec 2026 (issue 119, decision 15).
 */
export function useLifetime(setup: () => (() => void) | void): void {
  useEffect(setup, []);
}
