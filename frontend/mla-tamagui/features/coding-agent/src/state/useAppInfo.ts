import { Logger } from '@lib/logging';
import { useQuery } from '@tanstack/react-query';

import { useCodingAgent } from './useCases';
import type { AppInfo } from './useCases/device';

const EMPTY_INFO: AppInfo = { version: null, build: null };

/** The app's own identity, as the settings screens show it. */
export function useAppInfo(): AppInfo {
  const { run } = useCodingAgent();
  const { data } = useQuery({
    queryKey: ['coding-agent', 'app-info'],
    queryFn: async () => {
      try {
        return await run({ kind: 'LoadAppInfo' });
      } catch (error) {
        Logger.withError(error).warn('coding-agent.settings.app_info_failed');
        throw error;
      }
    },
    staleTime: Infinity,
    networkMode: 'always',
  });
  return data ?? EMPTY_INFO;
}
