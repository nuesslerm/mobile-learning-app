import { QueryClient } from '@tanstack/react-query';

// The ports read device storage: a failed read is shown with its retry button, never retried behind the learner's back.
export function createTamilQueryClient() {
  return new QueryClient({ defaultOptions: { queries: { retry: false }, mutations: { retry: false } } });
}
