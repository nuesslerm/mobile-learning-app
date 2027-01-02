import { useCallback } from 'react';

import { useCodingAgent } from './useCases';

/** Copies a text; the answer says whether the clipboard took it. */
export function useCopyMessage(): (text: string) => Promise<boolean> {
  const { run } = useCodingAgent();
  return useCallback((text) => run({ kind: 'CopyMessage', text }), [run]);
}
