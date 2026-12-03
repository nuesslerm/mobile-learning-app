import { QueryClient } from '@tanstack/react-query';

export function createLeetCodeQueryClient() {
  return new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: false } },
  });
}
