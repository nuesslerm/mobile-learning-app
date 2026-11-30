import type { ReactNode } from 'react';

/** Orca needs nothing around the whole app: its theme is mounted where a subtree's appearance is known. */
export function OrcaRootProvider({ children }: { children: ReactNode }) {
  return children;
}
