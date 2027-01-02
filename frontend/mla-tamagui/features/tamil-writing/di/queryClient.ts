import { QueryClient } from '@tanstack/react-query';

import type { TamilFontPort } from '../domain/font';

// The ports read device storage: a failed read is shown with its retry button, never retried behind the learner's back.
export function createTamilQueryClient(font: TamilFontPort) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false }, mutations: { retry: false } } });
  // A font an earlier visit loaded is there for the first frame.
  client.setQueryDefaults(['tamil-writing', 'font'], { initialData: () => (font.loaded() ? true : undefined) });
  return client;
}
