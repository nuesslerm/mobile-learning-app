import { appConfig } from '@lib/app-config';
import { captureRunId } from '@lib/app-platform';

import { isBareLaunch } from '../lib/launch';

// `wf ship eas --initial-route <route>` bakes the route into appConfig; a cold start without a deep link opens it.
export function redirectSystemPath({ path, initial }: { path: string; initial: boolean }): string {
  if (initial) captureRunId(path);
  if (process.env.EXPO_PUBLIC_DEVICE_LAB === '1' && process.env.EXPO_PUBLIC_DEVICE_INPUTS === '1')
    path = path.replace(/([?&])wfInput=[^&#]*(&?)/, (_, delimiter, more) => more ? delimiter : '');
  const route = appConfig.initialRoute;
  return initial && route && route !== '/' && isBareLaunch(path) ? route : path;
}
