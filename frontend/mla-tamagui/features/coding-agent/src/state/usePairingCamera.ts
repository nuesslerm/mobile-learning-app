import { Logger } from '@lib/logging';
import { queryOptions, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';

import { useCodingAgent, type CodingAgent } from './useCases';

function cameraPermissionQuery(run: CodingAgent['run']) {
  return queryOptions({
    queryKey: ['coding-agent', 'pairing-camera-permission'],
    queryFn: async () => {
      try {
        return await run({ kind: 'LoadCameraPermission' });
      } catch (error) {
        Logger.withError(error).warn('coding_agent.pairing.camera_status_failed');
        return { granted: false, canAskAgain: true };
      }
    },
    networkMode: 'always',
    // the learner may have granted the camera in Settings and come back
    refetchOnWindowFocus: 'always',
  });
}

export function usePairingCamera() {
  const { run } = useCodingAgent();
  const client = useQueryClient();
  const options = cameraPermissionQuery(run);
  const { data: permission } = useQuery(options);
  const { mutateAsync: request } = useMutation({
    networkMode: 'always',
    mutationFn: () => run({ kind: 'AskForCamera' }),
    onSuccess: async (value) => {
      await client.cancelQueries({ queryKey: options.queryKey, exact: true });
      client.setQueryData(options.queryKey, value);
    },
  });
  return { permission, request };
}
