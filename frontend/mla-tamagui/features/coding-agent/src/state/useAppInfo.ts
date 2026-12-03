// features/coding-agent/src/state/useAppInfo.ts
//
// The app's own identity, as the settings screens show it.

import { Logger } from '@lib/logging';
import { queryOptions, useQuery } from '@tanstack/react-query';

import type { AppInfoPort } from '../domain/ports';

import { useCodingAgentPorts } from './ports';

export interface AppInfo {
  /** The app's version, e.g. "1.0.0"; null when the build carries none. */
  version: string | null;
  /** The native build number; null when the build carries none. */
  build: string | null;
}

const EMPTY_INFO: AppInfo = { version: null, build: null };

function appInfoQuery(port: AppInfoPort) {
  return queryOptions({
    queryKey: ['coding-agent', 'app-info'],
    queryFn: async () => {
      try {
        const [version, build] = await Promise.all([port.version(), port.build()]);
        return { version, build };
      } catch (error) {
        Logger.withError(error).warn('coding-agent.settings.app_info_failed');
        throw error;
      }
    },
    staleTime: Infinity,
    networkMode: 'always',
  });
}

export function useAppInfo(): AppInfo {
  const { appInfo } = useCodingAgentPorts();
  return useQuery(appInfoQuery(appInfo)).data ?? EMPTY_INFO;
}
