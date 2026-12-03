import { Logger } from '@lib/logging';
import { queryOptions, useQuery } from '@tanstack/react-query';

import type { LeetCodeGatewayPort } from '../domain/ports';
import { useLeetCodeAuthStore } from './authStore';
import { useLeetCodePorts } from './ports';

const CAPTURE_STATUS_POLL_MS = 3000;

function loginStatusQuery(gateway: LeetCodeGatewayPort) {
  return queryOptions({
    queryKey: ['leetcode', 'login-status'],
    networkMode: 'always',
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    queryFn: async ({ signal }) => {
      const { setStatus } = useLeetCodeAuthStore.getState();
      try {
        const status = await gateway.userStatus();
        if (!signal.aborted) {
          Logger.info('leetcode.login.status_loaded', {
            isSignedIn: status.isSignedIn,
            hasUsername: status.username != null,
          });
          setStatus(status.isSignedIn, status.username);
        }
        return status;
      } catch (error) {
        if (!signal.aborted) {
          Logger.withError(error).warn('leetcode.login.status_load_failed');
          setStatus(false, null);
        }
        throw error;
      }
    },
  });
}

function captureStatusQuery(gateway: LeetCodeGatewayPort) {
  return queryOptions({
    queryKey: ['leetcode', 'capture-status'],
    networkMode: 'always',
    refetchOnWindowFocus: false,
    refetchInterval: CAPTURE_STATUS_POLL_MS,
    refetchIntervalInBackground: true,
    queryFn: async () => {
      try {
        return await gateway.loginCaptureStatus();
      } catch (error) {
        Logger.withError(error).warn('leetcode.login.capture_status_poll_failed');
        throw error;
      }
    },
  });
}

export function useLeetCodeLoginStatus(focused: boolean) {
  const { gateway } = useLeetCodePorts();
  const status = useQuery({ ...loginStatusQuery(gateway), enabled: focused });
  const capture = useQuery(captureStatusQuery(gateway));
  return {
    status: status.isError ? undefined : status.data,
    loading: status.isFetching,
    capture: capture.data,
    captureCheckedAt: capture.dataUpdatedAt,
  };
}
