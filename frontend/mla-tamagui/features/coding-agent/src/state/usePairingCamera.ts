import { Logger } from '@lib/logging';
import { queryOptions, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';

import type { PairingCameraPort } from '../domain/ports';

function cameraPermissionQuery(camera: PairingCameraPort) {
  return queryOptions({
    queryKey: ['coding-agent', 'pairing-camera-permission'],
    queryFn: async () => {
      try {
        return await camera.get();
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

export function usePairingCamera(camera: PairingCameraPort) {
  const client = useQueryClient();
  const options = cameraPermissionQuery(camera);
  const { data: permission } = useQuery(options);
  const { mutateAsync: request } = useMutation({
    networkMode: 'always',
    mutationFn: () => camera.request(),
    onSuccess: async (value) => {
      await client.cancelQueries({ queryKey: options.queryKey, exact: true });
      client.setQueryData(options.queryKey, value);
    },
  });
  return { permission, request };
}
