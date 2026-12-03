import { QueryClient } from '@tanstack/react-query';

export function createCodingAgentQueryClient() {
  return new QueryClient({ defaultOptions: { queries: { retry: false } } });
}
