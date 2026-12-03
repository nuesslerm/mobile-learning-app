import { QueryClientProvider } from '@tanstack/react-query';
import type { ReactNode } from 'react';

import type { TamilWritingPorts } from '../domain/ports';
import { TamilWritingPortsProvider } from '../state/ports';
import { createTamilQueryClient } from '../state/queryClient';

/** What the container gives a hook, over the ports a test hands in. */
export function tamilWritingWrapper(ports: TamilWritingPorts) {
  const client = createTamilQueryClient();
  return function TamilWritingHarness({ children }: { children: ReactNode }) {
    return <QueryClientProvider client={client}><TamilWritingPortsProvider value={ports}>{children}</TamilWritingPortsProvider></QueryClientProvider>;
  };
}
