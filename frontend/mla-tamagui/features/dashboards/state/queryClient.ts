import { QueryClient } from '@tanstack/react-query';

// The gateway answers with a status instead of throwing, and a screen asks once per visit: no retry, no refetch on focus.
export function createDashboardsQueryClient() {
  return new QueryClient({ defaultOptions: { queries: { retry: false, refetchOnWindowFocus: false } } });
}
