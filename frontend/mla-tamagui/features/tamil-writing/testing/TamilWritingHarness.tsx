import { bindUseCases } from '@lib/use-case';
import { QueryClientProvider } from '@tanstack/react-query';
import type { ReactNode } from 'react';

import { createTamilQueryClient } from '../di/queryClient';
import type { TamilFontPort } from '../domain/font';
import type { TamilWritingPorts } from '../domain/ports';
import { TamilWritingProvider, tamilWritingHandlers } from '../state/useCases';

const readyFont: TamilFontPort = { loaded: () => true, load: async () => {} };

/** What the container gives a hook, over the ports a test hands in. */
export function tamilWritingWrapper(ports: Omit<TamilWritingPorts, 'font'>) {
  const client = createTamilQueryClient(readyFont);
  const run = bindUseCases(tamilWritingHandlers, { font: readyFont, ...ports });
  return function TamilWritingHarness({ children }: { children: ReactNode }) {
    return <QueryClientProvider client={client}><TamilWritingProvider value={run}>{children}</TamilWritingProvider></QueryClientProvider>;
  };
}
